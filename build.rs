fn main() {
    // Sin esto, cargo no recompila al cambiar solo una migración.
    println!("cargo:rerun-if-changed=migrations");
}
