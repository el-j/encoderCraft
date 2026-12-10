//! The integration tests of `encodercraft-engine`, built as one test binary (AGENTS.md rule 30).
//! Each file here is a module, so its tests are named `<file>::<test>`.

mod fuzz_engine;
mod industry_e2e;
mod test_batch_queue_operations;
mod test_engine_ipc;
mod test_provider_lifecycle;
