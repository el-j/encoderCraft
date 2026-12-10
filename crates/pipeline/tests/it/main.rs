//! The integration tests of `encodercraft-pipeline`, built as one test binary (AGENTS.md rule 30).
//! Each file here is a module, so its tests are named `<file>::<test>`.

mod conformance;
mod fuzz_pipeline;
mod image_fixtures;
mod presets_conformance;
mod streaming;
mod test_blackbox_codec_matrix;
mod test_m52_upstream_codecs_matrix;
