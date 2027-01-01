set positional-arguments
export YUNXIU_HOME := justfile_directory() / ".yunxiu"

dev *args:
  cargo run -- "$@"

tui:
  cargo run -- --tui --stream

hello:
  cargo run -- --content "你好"

stream:
  cargo run -- --content "你好" --stream

fmt:
  cargo fmt --all

lint:
  cargo fmt --all --check
  cargo clippy --workspace --all-targets -- -D warnings

test:
  cargo test --workspace

check: lint test
