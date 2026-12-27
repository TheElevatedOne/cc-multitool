//! The catalogue is part of the program: a changed file in it builds the program again.

fn main() {
    println!("cargo:rerun-if-changed=../../catalog");
}
