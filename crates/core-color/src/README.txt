crates/core-color/src/
======================

grade.rs     What a grade is, and the maths from it to a gamma ramp. The page
             does the same for its preview (frontend/src/components/displaycolor).
hardware.rs  The screen and driver behind a trait, so tests use a fake one.
nvidia.rs    Digital vibrance and hue through nvapi64.dll, loaded when needed.
amd.rs       Saturation and hue through atiadlxx.dll, loaded when needed.
engine.rs    Keeps the grades, puts them on the screens, watches them, and puts
             everything back.
