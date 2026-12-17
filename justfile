export YUNXIU_HOME := justfile_directory() / ".yunxiu"

default: dev

dev:
  cargo run
lint:
  cargo clippy
