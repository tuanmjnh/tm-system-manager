# tm-domain

Trách nhiệm: entities, value objects, error taxonomy. Không phụ thuộc OS/UI/storage.
Public API: (Phase 0) `TmError`, `ErrorCode`, `GLOBAL_SETTINGS_SCHEMA_VERSION`.
Phụ thuộc: `thiserror` (không có phụ thuộc OS/UI/storage).
Test: `cargo test -p tm-domain`
