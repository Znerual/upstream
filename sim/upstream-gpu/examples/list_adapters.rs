//! Prints the GPU adapters wgpu finds, with the index that `AdapterChoice::Index` takes.
fn main() {
    for line in upstream_gpu::list_adapters() {
        println!("{line}");
    }
}
