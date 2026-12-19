# Bluetooth LE through btleplug, not WinRT directly

Earmate for Sony calls WinRT Bluetooth itself because it is Windows-only. Deskmate ships on Windows first but must reach macOS and Linux, so it uses the btleplug crate, which wraps WinRT, CoreBluetooth and BlueZ behind one API. It sits behind a trait in `core`, so the Speaker logic is tested with fakes and the crate can be swapped for direct WinRT if btleplug proves unreliable on Windows.
