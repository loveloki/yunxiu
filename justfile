set positional-arguments
export YUNXIU_HOME := justfile_directory() / ".yunxiu"

dev *args:
  cargo run -- "$@"
lint:
  cargo clippy
