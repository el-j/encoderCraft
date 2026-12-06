//! Bounded zero-copy media packets over a local shared-memory service.
//!
//! This is a **push/subscribe** contract: a producer publishes timestamped packets and a consumer
//! reads them in order. It is not a request-by-time frame API (a consumer cannot ask for frame N),
//! so it does not replace the frame-request direction discussed in storytold/filmcraft#1024.
//!
//! The crate is deliberately self-contained and stays in encoderCraft until a second application
//! links it, so the header and producer protocol may still change. `pts` and `duration` are plain
//! integers in the stream's own units and are expected to move to the shared rational time type
//! (storytold/craft-libs#15) rather than grow a second time type.
//!
//! Producer protocol: [`SharedStreamPublisher::wait_for_subscriber`], then
//! [`SharedStreamPublisher::publish_with`] for each packet, then [`SharedStreamPublisher::finish`].
//! Skipping the first or last step loses packets (see `publish_with`).

use std::fmt::Display;
use std::panic::{AssertUnwindSafe, catch_unwind};

use encodercraft_core::EncoderError;
use iceoryx2::node::{Node, NodeBuilder};
use iceoryx2::port::update_connections::UpdateConnections as _;
use iceoryx2::port::{backpressure_strategy::BackpressureStrategy, publisher::Publisher, subscriber::Subscriber};
use iceoryx2::prelude::PortFactory as _;
use iceoryx2::service::{ipc, port_factory::publish_subscribe::PortFactory, service_name::ServiceName};

const HEADER_SIZE: usize = 32;
const HEADER_MAGIC: &[u8; 4] = b"ECST";
const HEADER_VERSION: u16 = 1;
const STREAM_BUFFER_DEPTH: usize = 2;
const ATTACH_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10);
const NODE_CREATE_ATTEMPTS: u32 = 20;

/// Maximum media payload accepted in a single shared-memory packet.
pub const MAX_SHARED_STREAM_PAYLOAD_BYTES: usize = 512 * 1024 * 1024;

type IpcService = ipc::Service;
type SharedService = PortFactory<IpcService, [u8], ()>;
type SharedPublisher = Publisher<IpcService, [u8], ()>;
type SharedSubscriber = Subscriber<IpcService, [u8], ()>;
type SharedSample = iceoryx2::sample::Sample<IpcService, [u8], ()>;

struct PanicDrop<T> {
    value: Option<T>,
}

impl<T> PanicDrop<T> {
    fn new(value: T) -> Self {
        Self { value: Some(value) }
    }

    fn with<R>(&self, action: &str, f: impl FnOnce(&T) -> Result<R, EncoderError>) -> Result<R, EncoderError> {
        let Some(value) = self.value.as_ref() else {
            return Err(EncoderError::Internal(format!("{action}: shared stream resource is no longer available")));
        };
        f(value)
    }

    fn get(&self) -> Option<&T> {
        self.value.as_ref()
    }
}

impl<T> Drop for PanicDrop<T> {
    fn drop(&mut self) {
        let Some(value) = self.value.take() else {
            return;
        };
        if let Err(payload) = catch_unwind(AssertUnwindSafe(|| drop(value))) {
            std::mem::forget(payload);
            log_cleanup_panic();
        }
    }
}

fn log_cleanup_panic() {
    if let Err(payload) = catch_unwind(|| log::error!("shared stream cleanup panicked; the process was kept running")) {
        std::mem::forget(payload);
    }
}

fn caught_iceoryx_panic<T>(action: &str, f: impl FnOnce() -> Result<T, EncoderError>) -> Result<T, EncoderError> {
    match catch_unwind(AssertUnwindSafe(f)) {
        Ok(result) => result,
        Err(payload) => {
            std::mem::forget(payload);
            Err(EncoderError::Io(format!("{action}: shared-memory backend panicked")))
        }
    }
}

/// Media packet category carried by the shared stream.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u16)]
pub enum SharedStreamKind {
    VideoFrame = 1,
    AudioSamples = 2,
    EndOfStream = 3,
}

impl TryFrom<u16> for SharedStreamKind {
    type Error = EncoderError;

    fn try_from(value: u16) -> Result<Self, Self::Error> {
        match value {
            1 => Ok(Self::VideoFrame),
            2 => Ok(Self::AudioSamples),
            3 => Ok(Self::EndOfStream),
            _ => Err(EncoderError::InvalidJobSpec(format!("unknown shared stream packet kind {value}"))),
        }
    }
}

/// Fixed metadata placed before each packet's shared payload.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SharedStreamHeader {
    pub kind: SharedStreamKind,
    pub pts: i64,
    pub duration: i64,
    pub payload_bytes: u64,
}

/// Producer for bounded shared-memory media packets.
pub struct SharedStreamPublisher {
    state: PublisherState,
    max_payload_bytes: usize,
}

struct PublisherState {
    publisher: PanicDrop<SharedPublisher>,
    service: PanicDrop<SharedService>,
    _node: PanicDrop<Node<IpcService>>,
}

impl SharedStreamPublisher {
    /// Creates or opens a local stream service. `service_name` must be a valid iceoryx2 name.
    ///
    /// `max_payload_bytes` is the largest packet this publisher will send. Shared memory is
    /// reserved for it up front (and committed immediately on Windows), so size it to the stream
    /// rather than to [`MAX_SHARED_STREAM_PAYLOAD_BYTES`].
    pub fn create(service_name: &str, max_payload_bytes: usize) -> Result<Self, EncoderError> {
        caught_iceoryx_panic("create shared stream publisher", || Self::create_inner(service_name, max_payload_bytes))
    }

    fn create_inner(service_name: &str, max_payload_bytes: usize) -> Result<Self, EncoderError> {
        if max_payload_bytes == 0 || max_payload_bytes > MAX_SHARED_STREAM_PAYLOAD_BYTES {
            return Err(EncoderError::InvalidJobSpec(format!(
                "shared stream capacity {max_payload_bytes} must be between 1 and {MAX_SHARED_STREAM_PAYLOAD_BYTES} bytes"
            )));
        }
        let node = PanicDrop::new(shared_node()?);
        let name = ServiceName::new(service_name).map_err(|error| EncoderError::InvalidJobSpec(format!("invalid shared stream name: {error}")))?;
        let service = PanicDrop::new(node.with("create shared stream publisher", |node| stream_service(node, &name))?);
        let publisher = PanicDrop::new(service.with("create shared stream publisher", |service| {
            service
                .publisher_builder()
                .initial_max_slice_len(max_payload_bytes.saturating_add(HEADER_SIZE))
                .max_loaned_samples(STREAM_BUFFER_DEPTH)
                .backpressure_strategy(BackpressureStrategy::RetryUntilDelivered)
                .create()
                .map_err(|error| io_error("create shared stream publisher", error))
        })?);

        Ok(Self { state: PublisherState { publisher, service, _node: node }, max_payload_bytes })
    }

    /// Blocks until a receiver is attached or `timeout` elapses. Packets published while no
    /// receiver is attached are dropped, so producers call this before the first packet.
    pub fn wait_for_subscriber(&self, timeout: std::time::Duration) -> bool {
        match caught_iceoryx_panic("wait for shared stream subscriber", || Ok(self.wait_for_subscriber_inner(timeout))) {
            Ok(attached) => attached,
            Err(error) => {
                log::error!("{error}");
                false
            }
        }
    }

    fn wait_for_subscriber_inner(&self, timeout: std::time::Duration) -> bool {
        let deadline = std::time::Instant::now() + timeout;
        self.state
            .service
            .with("wait for shared stream subscriber", |service| {
                self.state.publisher.with("wait for shared stream subscriber", |publisher| {
                    loop {
                        if service.dynamic_config().number_of_subscribers() > 0 && publisher.update_connections().is_ok() {
                            return Ok(true);
                        }
                        if std::time::Instant::now() >= deadline {
                            return Ok(false);
                        }
                        std::thread::sleep(std::time::Duration::from_millis(2));
                    }
                })
            })
            .unwrap_or_else(|error| {
                log::error!("{error}");
                false
            })
    }

    /// Publishes the end-of-stream packet, then keeps the stream alive until every receiver has
    /// detached or `timeout` elapses. Packets live in the publisher's shared memory, so dropping a
    /// publisher while receivers still hold unread packets would discard them.
    pub fn finish(self, timeout: std::time::Duration) -> Result<bool, EncoderError> {
        caught_iceoryx_panic("finish shared stream publisher", || self.finish_inner(timeout))
    }

    fn finish_inner(self, timeout: std::time::Duration) -> Result<bool, EncoderError> {
        self.publish_with(SharedStreamHeader { kind: SharedStreamKind::EndOfStream, pts: 0, duration: 0, payload_bytes: 0 }, |_| Ok(()))?;
        let deadline = std::time::Instant::now() + timeout;
        self.state.service.with("finish shared stream publisher", |service| {
            while service.dynamic_config().number_of_subscribers() > 0 {
                if std::time::Instant::now() >= deadline {
                    return Ok(false);
                }
                std::thread::sleep(std::time::Duration::from_millis(2));
            }
            Ok(true)
        })
    }

    /// Loans shared memory to the caller, which fills it in place before publication.
    ///
    /// The callback writes directly into the shared sample; media bytes are not copied into a
    /// socket buffer or serialized `Vec`.
    pub fn publish_with(&self, header: SharedStreamHeader, mut fill: impl FnMut(&mut [u8]) -> Result<(), EncoderError>) -> Result<(), EncoderError> {
        caught_iceoryx_panic("publish shared stream packet", || self.publish_with_inner(header, &mut fill))
    }

    fn publish_with_inner(
        &self,
        header: SharedStreamHeader,
        fill: &mut impl FnMut(&mut [u8]) -> Result<(), EncoderError>,
    ) -> Result<(), EncoderError> {
        if header.payload_bytes > self.max_payload_bytes as u64 {
            return Err(EncoderError::InvalidJobSpec(format!(
                "shared stream payload ({} bytes) exceeds this stream's {} byte capacity",
                header.payload_bytes, self.max_payload_bytes
            )));
        }
        if header.kind == SharedStreamKind::EndOfStream && header.payload_bytes != 0 {
            return Err(EncoderError::InvalidJobSpec("end-of-stream packet cannot contain media bytes".into()));
        }

        let payload_len = usize::try_from(header.payload_bytes)
            .map_err(|_| EncoderError::InvalidJobSpec("shared stream payload length exceeds this platform's address space".into()))?;
        let sample_len =
            HEADER_SIZE.checked_add(payload_len).ok_or_else(|| EncoderError::InvalidJobSpec("shared stream packet size overflow".into()))?;

        // A receiver that has registered but not finished connecting drops packets once the
        // connection buffer is full, and `send` reports that as zero deliveries. Retry until it is
        // connected, or give up when it detaches or never connects.
        let deadline = std::time::Instant::now() + ATTACH_TIMEOUT;
        self.state.service.with("publish shared stream packet", |service| {
            self.state.publisher.with("publish shared stream packet", |publisher| {
                loop {
                    let mut sample = publisher.loan_slice(sample_len).map_err(|error| io_error("loan shared stream sample", error))?;
                    let bytes = sample.payload_mut();
                    let (header_bytes, media_bytes) = bytes.split_at_mut(HEADER_SIZE);
                    encode_header(header, header_bytes)?;
                    fill(media_bytes)?;
                    let delivered = sample.send().map_err(|error| io_error("publish shared stream sample", error))?;
                    if delivered > 0 || service.dynamic_config().number_of_subscribers() == 0 {
                        return Ok(());
                    }
                    if std::time::Instant::now() >= deadline {
                        return Err(EncoderError::Io("shared stream receiver attached but never connected".into()));
                    }
                    std::thread::sleep(std::time::Duration::from_millis(1));
                    publisher.update_connections().map_err(|error| io_error("update shared stream connections", error))?;
                }
            })
        })
    }
}

/// Consumer for bounded shared-memory media packets.
pub struct SharedStreamReceiver {
    state: ReceiverState,
}

struct ReceiverState {
    subscriber: PanicDrop<SharedSubscriber>,
    _service: PanicDrop<SharedService>,
    _node: PanicDrop<Node<IpcService>>,
}

impl SharedStreamReceiver {
    /// Opens or creates a local stream service and subscribes to its shared samples.
    pub fn open(service_name: &str) -> Result<Self, EncoderError> {
        caught_iceoryx_panic("open shared stream receiver", || Self::open_inner(service_name))
    }

    fn open_inner(service_name: &str) -> Result<Self, EncoderError> {
        let node = PanicDrop::new(shared_node()?);
        let name = ServiceName::new(service_name).map_err(|error| EncoderError::InvalidJobSpec(format!("invalid shared stream name: {error}")))?;
        let service = PanicDrop::new(node.with("open shared stream receiver", |node| stream_service(node, &name))?);
        let subscriber = PanicDrop::new(service.with("open shared stream receiver", |service| {
            service.subscriber_builder().create().map_err(|error| io_error("create shared stream subscriber", error))
        })?);

        Ok(Self { state: ReceiverState { subscriber, _service: service, _node: node } })
    }

    /// Receives the next packet without copying its media payload.
    pub fn receive(&self) -> Result<Option<SharedStreamPacket>, EncoderError> {
        caught_iceoryx_panic("receive shared stream packet", || self.receive_inner())
    }

    fn receive_inner(&self) -> Result<Option<SharedStreamPacket>, EncoderError> {
        let Some(sample) = self.state.subscriber.with("receive shared stream packet", |subscriber| {
            subscriber.receive().map_err(|error| io_error("receive shared stream sample", error))
        })?
        else {
            return Ok(None);
        };
        let sample = PanicDrop::new(sample);
        let bytes =
            sample.get().ok_or_else(|| EncoderError::Internal("receive shared stream packet: sample is no longer available".into()))?.payload();
        let header_bytes =
            bytes.get(..HEADER_SIZE).ok_or_else(|| EncoderError::InvalidJobSpec("shared stream packet is shorter than its header".into()))?;
        let header = decode_header(header_bytes)?;
        let payload =
            bytes.get(HEADER_SIZE..).ok_or_else(|| EncoderError::InvalidJobSpec("shared stream packet has an invalid payload range".into()))?;
        if payload.len() as u64 != header.payload_bytes {
            return Err(EncoderError::InvalidJobSpec(format!(
                "shared stream packet declares {} bytes but contains {}",
                header.payload_bytes,
                payload.len()
            )));
        }
        if header.payload_bytes > MAX_SHARED_STREAM_PAYLOAD_BYTES as u64 {
            return Err(EncoderError::InvalidJobSpec(format!("shared stream payload exceeds the {MAX_SHARED_STREAM_PAYLOAD_BYTES} byte limit")));
        }

        Ok(Some(SharedStreamPacket { header, sample }))
    }
}

/// Received packet. Its payload remains in shared memory for this value's lifetime.
pub struct SharedStreamPacket {
    pub header: SharedStreamHeader,
    sample: PanicDrop<SharedSample>,
}

impl SharedStreamPacket {
    /// Borrows the media bytes directly from the shared-memory sample.
    pub fn payload(&self) -> Result<&[u8], EncoderError> {
        let sample = self.sample.get().ok_or_else(|| EncoderError::Internal("read shared stream packet: sample is no longer available".into()))?;
        sample.payload().get(HEADER_SIZE..).ok_or_else(|| EncoderError::InvalidJobSpec("shared stream packet is shorter than its header".into()))
    }
}

/// Attempts to open or create a service; the two ends of a stream create it concurrently and the
/// loser of that race (seen on Windows) gets a transient failure that a retry resolves.
const SERVICE_OPEN_ATTEMPTS: u32 = 20;

fn shared_node() -> Result<Node<IpcService>, EncoderError> {
    let mut attempt = 1;
    loop {
        let node = caught_iceoryx_panic("create shared stream node", || {
            NodeBuilder::new().create::<IpcService>().map_err(|error| io_error("create shared stream node", error))
        });
        match node {
            Ok(node) => return Ok(node),
            Err(error) if attempt >= NODE_CREATE_ATTEMPTS => return Err(error),
            Err(_) => {
                attempt += 1;
                std::thread::sleep(std::time::Duration::from_millis(25));
            }
        }
    }
}

fn stream_service(node: &Node<IpcService>, name: &ServiceName) -> Result<SharedService, EncoderError> {
    let mut attempt = 1;
    loop {
        let opened = caught_iceoryx_panic("open shared stream service", || {
            node.service_builder(name)
                .publish_subscribe::<[u8]>()
                .enable_safe_overflow(false)
                .subscriber_max_borrowed_samples(STREAM_BUFFER_DEPTH)
                .history_size(0)
                .subscriber_max_buffer_size(STREAM_BUFFER_DEPTH)
                .open_or_create()
                .map_err(|error| io_error("open shared stream service", error))
        });
        match opened {
            Ok(service) => return Ok(service),
            Err(error) if attempt >= SERVICE_OPEN_ATTEMPTS => return Err(error),
            Err(_) => {
                attempt += 1;
                std::thread::sleep(std::time::Duration::from_millis(25));
            }
        }
    }
}

fn encode_header(header: SharedStreamHeader, bytes: &mut [u8]) -> Result<(), EncoderError> {
    if bytes.len() != HEADER_SIZE {
        return Err(EncoderError::Internal("shared stream header buffer has an invalid size".into()));
    }
    bytes.get_mut(0..4).ok_or_else(|| EncoderError::Internal("shared stream header buffer is truncated".into()))?.copy_from_slice(HEADER_MAGIC);
    bytes
        .get_mut(4..6)
        .ok_or_else(|| EncoderError::Internal("shared stream header buffer is truncated".into()))?
        .copy_from_slice(&HEADER_VERSION.to_le_bytes());
    bytes
        .get_mut(6..8)
        .ok_or_else(|| EncoderError::Internal("shared stream header buffer is truncated".into()))?
        .copy_from_slice(&(header.kind as u16).to_le_bytes());
    bytes
        .get_mut(8..16)
        .ok_or_else(|| EncoderError::Internal("shared stream header buffer is truncated".into()))?
        .copy_from_slice(&header.pts.to_le_bytes());
    bytes
        .get_mut(16..24)
        .ok_or_else(|| EncoderError::Internal("shared stream header buffer is truncated".into()))?
        .copy_from_slice(&header.duration.to_le_bytes());
    bytes
        .get_mut(24..32)
        .ok_or_else(|| EncoderError::Internal("shared stream header buffer is truncated".into()))?
        .copy_from_slice(&header.payload_bytes.to_le_bytes());
    Ok(())
}

fn decode_header(bytes: &[u8]) -> Result<SharedStreamHeader, EncoderError> {
    if bytes.len() != HEADER_SIZE {
        return Err(EncoderError::InvalidJobSpec("shared stream header has an invalid size".into()));
    }
    let magic = bytes.get(0..4).ok_or_else(|| EncoderError::InvalidJobSpec("shared stream header is truncated".into()))?;
    if magic != HEADER_MAGIC {
        return Err(EncoderError::InvalidJobSpec("shared stream header has an invalid signature".into()));
    }
    let version = read_u16(bytes, 4)?;
    if version != HEADER_VERSION {
        return Err(EncoderError::InvalidJobSpec(format!("unsupported shared stream protocol version {version}")));
    }

    Ok(SharedStreamHeader {
        kind: SharedStreamKind::try_from(read_u16(bytes, 6)?)?,
        pts: read_i64(bytes, 8)?,
        duration: read_i64(bytes, 16)?,
        payload_bytes: read_u64(bytes, 24)?,
    })
}

fn read_u16(bytes: &[u8], offset: usize) -> Result<u16, EncoderError> {
    let end = offset.checked_add(2).ok_or_else(|| EncoderError::InvalidJobSpec("shared stream header offset overflow".into()))?;
    let raw = bytes.get(offset..end).ok_or_else(|| EncoderError::InvalidJobSpec("shared stream header is truncated".into()))?;
    let value: [u8; 2] = raw.try_into().map_err(|_| EncoderError::InvalidJobSpec("shared stream header field has an invalid size".into()))?;
    Ok(u16::from_le_bytes(value))
}

fn read_i64(bytes: &[u8], offset: usize) -> Result<i64, EncoderError> {
    let end = offset.checked_add(8).ok_or_else(|| EncoderError::InvalidJobSpec("shared stream header offset overflow".into()))?;
    let raw = bytes.get(offset..end).ok_or_else(|| EncoderError::InvalidJobSpec("shared stream header is truncated".into()))?;
    let value: [u8; 8] = raw.try_into().map_err(|_| EncoderError::InvalidJobSpec("shared stream header field has an invalid size".into()))?;
    Ok(i64::from_le_bytes(value))
}

fn read_u64(bytes: &[u8], offset: usize) -> Result<u64, EncoderError> {
    let end = offset.checked_add(8).ok_or_else(|| EncoderError::InvalidJobSpec("shared stream header offset overflow".into()))?;
    let raw = bytes.get(offset..end).ok_or_else(|| EncoderError::InvalidJobSpec("shared stream header is truncated".into()))?;
    let value: [u8; 8] = raw.try_into().map_err(|_| EncoderError::InvalidJobSpec("shared stream header field has an invalid size".into()))?;
    Ok(u64::from_le_bytes(value))
}

fn io_error(action: &str, error: impl Display) -> EncoderError {
    EncoderError::Io(format!("{action}: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::process::Command;
    use std::sync::atomic::{AtomicU64, Ordering};

    #[test]
    fn escaped_backend_panics_become_errors() {
        let result = caught_iceoryx_panic("synthetic backend action", || -> Result<(), EncoderError> {
            panic!("synthetic shared-memory panic");
        });

        assert!(matches!(result, Err(EncoderError::Io(_))));
    }

    #[test]
    fn multiple_backend_destructors_do_not_abort() {
        const CHILD: &str = "ENCODERCRAFT_SHARED_STREAM_DESTRUCTOR_CHILD";
        struct PanicOnDrop;
        impl Drop for PanicOnDrop {
            fn drop(&mut self) {
                panic!("synthetic shared-memory destructor panic");
            }
        }
        if std::env::var_os(CHILD).is_some() {
            drop([PanicDrop::new(PanicOnDrop), PanicDrop::new(PanicOnDrop)]);
            return;
        }

        let output = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "tests::multiple_backend_destructors_do_not_abort", "--nocapture"])
            .env(CHILD, "1")
            .output()
            .unwrap();
        assert!(output.status.success(), "child failed: {}", String::from_utf8_lossy(&output.stderr));
    }

    #[test]
    fn panicking_caught_payload_does_not_abort() {
        const CHILD: &str = "ENCODERCRAFT_SHARED_STREAM_PAYLOAD_CHILD";
        struct PanicPayload;
        impl Drop for PanicPayload {
            fn drop(&mut self) {
                panic!("synthetic panic-payload destructor panic");
            }
        }

        if std::env::var_os(CHILD).is_some() {
            let result = caught_iceoryx_panic("synthetic payload panic", || -> Result<(), EncoderError> {
                std::panic::panic_any(PanicPayload);
            });
            assert!(matches!(result, Err(EncoderError::Io(_))));
            return;
        }

        let output = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "tests::panicking_caught_payload_does_not_abort", "--nocapture"])
            .env(CHILD, "1")
            .output()
            .unwrap();
        assert!(output.status.success(), "child failed: {}", String::from_utf8_lossy(&output.stderr));
    }

    #[test]
    fn publish_callback_panics_become_errors() {
        let publisher = SharedStreamPublisher::create(&service_name(), 64).unwrap();
        let result = publisher.publish_with(
            SharedStreamHeader { kind: SharedStreamKind::VideoFrame, pts: 0, duration: 1, payload_bytes: 4 },
            |_| -> Result<(), EncoderError> { panic!("synthetic packet callback panic") },
        );

        assert!(matches!(result, Err(EncoderError::Io(_))));
    }

    fn service_name() -> String {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        format!("encodercraft/stream-test-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed))
    }

    #[test]
    fn packet_payload_borrows_received_sample_without_copying() {
        let name = service_name();
        let publisher = SharedStreamPublisher::create(&name, 64).unwrap();
        let receiver = SharedStreamReceiver::open(&name).unwrap();

        publisher
            .publish_with(SharedStreamHeader { kind: SharedStreamKind::VideoFrame, pts: 24, duration: 1, payload_bytes: 4 }, |payload| {
                payload.copy_from_slice(&[1, 2, 3, 4]);
                Ok(())
            })
            .unwrap();

        let packet = receiver.receive().unwrap().expect("published packet");
        assert_eq!(packet.header.kind, SharedStreamKind::VideoFrame);
        assert_eq!(packet.header.pts, 24);
        assert_eq!(packet.payload().unwrap(), &[1, 2, 3, 4]);
        let sample = packet.sample.get().unwrap();
        assert_eq!(packet.payload().unwrap().as_ptr(), sample.payload().get(HEADER_SIZE..).unwrap().as_ptr());
    }

    #[test]
    fn oversized_payload_is_rejected_before_a_shared_sample_is_loaned() {
        let publisher = SharedStreamPublisher::create(&service_name(), 64).unwrap();
        let fill_called = Cell::new(false);
        let result =
            publisher.publish_with(SharedStreamHeader { kind: SharedStreamKind::VideoFrame, pts: 0, duration: 1, payload_bytes: 65 }, |_| {
                fill_called.set(true);
                Ok(())
            });

        assert!(result.is_err());
        assert!(!fill_called.get());
    }

    #[test]
    fn capacity_must_be_between_one_byte_and_the_protocol_limit() {
        assert!(SharedStreamPublisher::create(&service_name(), 0).is_err());
        assert!(SharedStreamPublisher::create(&service_name(), MAX_SHARED_STREAM_PAYLOAD_BYTES + 1).is_err());
    }
}
