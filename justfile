set positional-arguments
export YUNXIU_HOME := justfile_directory() / ".yunxiu"

dev *args:
  cargo run -- "$@"
hello:
  cargo run -- --content "你好"
lint:
  cargo clippy
