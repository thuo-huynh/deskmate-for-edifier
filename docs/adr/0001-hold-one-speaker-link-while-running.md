# Hold the Speaker Link for as long as the app runs

A Speaker accepts only one BLE control connection, and reconnecting while it is idle can take about 30 seconds or show no services at all. The app opens the Speaker Link at start and keeps it, so changes are instant and turning the volume knob shows up in the app right away. The cost is that the phone's ConneX app cannot connect while Deskmate runs; the tray offers Release for that. We rejected connecting only while the window is open, or once per change, because both make every change slow and unreliable.
