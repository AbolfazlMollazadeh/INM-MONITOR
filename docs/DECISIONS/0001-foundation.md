# 0001 · Accepted in Phase 0

A standalone installation needs local observations even when every remote service is down. Keep collection in the server process by default and isolate agent transport behind an optional deployment boundary. This saves an extra daemon but requires explicit CPU and queue budgets inside the server.

Start with one dependency-free Rust library and a committed workspace lockfile. Defer separate binaries until their behavior can be tested. Prefer SQLite for a single host to reduce operational dependencies. Revisit the writer model using measured contention before enabling PostgreSQL for larger deployments.
