# Security model

The library is an in-process editor. It treats graph metadata as opaque strings and performs no code execution, network access, or filesystem access. Deserialization is not a trust boundary by itself: applications loading files from users should cap input size, handle errors, and validate metadata before passing it to plugins or command runners.

Graph::from_json and Graph::to_json now validate structure, and Graph::from_json_with_limit checks the supplied UTF-8 input length before parsing. Enforce file size limits during reading as well as parsing. Direct Serde deserialization and public mutable node data require an explicit Graph::validate() check. Structural validation does not enforce application-defined port kinds, cycle policies, metadata semantics, or resource quotas.
