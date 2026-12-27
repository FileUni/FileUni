cargo install cargo-edit
cargo install cargo-release


./script/release.sh 0.1.1-alpha.1
cargo set-version 0.1.1-alpha.1 --workspace
 ./script/release.sh 0.0.2-alpha4.2
