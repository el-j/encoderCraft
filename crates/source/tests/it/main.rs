//! The integration tests of `encodercraft-source`, built as one test binary (AGENTS.md rule 30).
//! Each file here is a module, so its tests are named `<file>::<test>`.

mod decoders;
mod fuzz_decoders;
mod malformed_media;
