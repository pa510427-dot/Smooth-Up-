# Third-party notices

SmoothUp itself is licensed under the Apache License, Version 2.0
(see LICENSE). The following third-party components are used or
referenced. Model weights are not distributed in this repository;
they are downloaded by the user with SHA-256 pinning.

| Component | License (as recorded) | Notes |
|---|---|---|
| Real-CUGAN (model architecture/weights) | MIT | Converted ONNX distribution license to be re-verified before bundling |
| Real-ESRGAN | BSD-3-Clause | Copyright notice and disclaimer must be retained |
| ONNX Runtime | MIT | Verify NOTICE requirements for bundled binaries |
| OpenVINO / OpenVINO EP plugin | Apache-2.0 | Verify NOTICE requirements for bundled binaries |
| Rust crates | See Cargo.lock | Audit with `cargo license` before release |

This list is a working record, not legal advice. Re-verify each
component's license at release time.
