# tm-core

Trách nhiệm: use case dùng chung cho CLI và GUI (settings, doctor, sau này registry/build/deploy).
Public API: (Phase 0) `settings`, `doctor`, `write_atomic`.
Phụ thuộc: `tm-domain`, `tm-platform`, `serde`, `serde_json`, `uuid`.
Test: `cargo test -p tm-core`
