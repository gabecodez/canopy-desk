fn main() {
    #[cfg(windows)]
    winres::WindowsResource::new()
        .set_icon("assets/canopy.ico")
        .compile()
        .unwrap();
}
