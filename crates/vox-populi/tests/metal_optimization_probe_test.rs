#[test]
fn test_probe_apple_silicon_memory_invariants() {
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    {
        use sysinfo::System;
        let mut sys = System::new();
        sys.refresh_memory();
        let total_ram_mb = sys.total_memory() / (1024 * 1024);
        assert!(total_ram_mb > 0, "RAM must be detected");
        let ceiling_75 = (total_ram_mb * 3) / 4;
        let headroom = total_ram_mb - ceiling_75;
        assert!(headroom >= 2048, "Must preserve >= 2GB headroom");

        let summary = vox_populi::mens::hardware::macos_metal::probe_metal()
            .expect("probe_metal should return Some on Apple Silicon macOS");
        // `probe_metal` uses `MTLDevice::recommendedMaxWorkingSetSize` (driver-reported
        // working set, typically ~75-85% of unified memory depending on macOS/RAM size).
        assert!(
            summary.vram_mb >= ceiling_75 && summary.vram_mb < total_ram_mb,
            "probe_metal vram_mb ({}) must lie in [{ceiling_75}, {total_ram_mb})",
            summary.vram_mb
        );
        assert!(
            total_ram_mb - summary.vram_mb >= 2048,
            "probe_metal must leave >= 2GB OS headroom (total={total_ram_mb}, vram={})",
            summary.vram_mb
        );
    }
}
