# Battery Rust

Experimental Magisk module for arm64 Android 13. It samples battery sysfs
once per second and records a row every minute. History rotates at 2 MB.
Charging status changes also create a history row. Notification refresh defaults
to five seconds and can be changed in Settings. The dashboard refreshes every
five seconds. Screen and charging timelines use recorded minute samples.
Awake and deep sleep are not currently measured.
The battery chart can show the last 24 hours or samples since the latest
observed unplug/charging transition. If the transition is missing, it falls
back to 24 hours with a notice. Screen-on/off time estimates require at least
five minutes and two percentage points of observed change per screen state.
The history session gap setting is stored in the dashboard browser's local
storage. Status changes always split sessions.
Settings can export and restore history CSV files. Restore replaces the current
history and saves a copy as history.before-restore.csv.
The local dashboard opens from the Magisk module action or at
`http://127.0.0.1:8765/`. It has no network access beyond loopback.

## Build

The build script looks for Rust and Android NDK in the sibling `toolchains/`
directory. Override `RUSTUP_HOME`, `CARGO_HOME`, or `ANDROID_NDK_HOME` if needed.
Install Node.js and run `npm ci` once to install the pinned Tailwind CSS tools.
Run `bash build.sh` to compile CSS and Rust. The generated stylesheet is
embedded in the daemon and needs no network or Node.js on Android. The resulting ZIP can be
installed in Magisk. Installation requires a reboot.

After updating in Magisk, press the module's Action button to apply the staged
daemon and companion without reboot. Magisk still keeps the update staged for
the next boot. Automatic execution during installation is not reliable.
If needed, run `su -c 'sh /data/adb/modules_update/battery_rust/apply-live.sh'`
from a root terminal or ADB. The live process is temporary until the next boot.
If live application fails, reboot to activate the staged module.

## Notifications

Android notifications report 20% or lower, 80% or higher, battery temperature
at 45°C or higher, and charger connection changes. Alerts reset after
recovery above 25%, below 75%, or at 42°C respectively. They do not control
charging. The module installs the Battery Rust companion at boot. Open it
from the Magisk action or launcher and grant notification permission.
Use its test button to verify delivery.
The companion also offers power or percentage status icons and a compact
icon option. Android controls notification priority through its channel
settings. A home-screen widget shows battery level and status; the daemon
requests a refresh once per minute while running.

## Battery health

Enter the battery's rated design capacity in mAh in the dashboard's Battery
Health section and press Save. The value is stored locally in
`/data/adb/battery-rust/design_mAh`. The estimate compares reported full
capacity with the entered value. Use the battery label or manufacturer rating.

Charging-session estimates integrate the battery's reported current while
charging and divide the accumulated charge by the percentage increase.
Sessions require at least a 10 percentage-point increase and two minutes of
continuous samples. Gaps, current sign changes and percentage reversals split
sessions. The latest 20 accepted sessions are saved locally in
`/data/adb/battery-rust/charge-sessions.csv`. Confidence labels are heuristics
based on session count and total percentage coverage. Sensor accuracy, rounded
percentages and background use can affect the estimate. Cycle count is shown
separately and is not used in the calculation.

The signed companion APK is bundled in the module. To rebuild it, set
`JAVA_HOME`, `ANDROID_HOME`, `ANDROID_BUILD_TOOLS` and `ANDROID_JAR` and run
`bash companion/build.sh` before `bash build.sh`. Set
`BATTERY_RUST_KEYSTORE` to the same private keystore for every release.
Keep this key backed up privately. Changing it prevents in-place APK updates.

## Charging

Battery Rust only monitors charging. Android and the kernel manage charging
limits. On upgrade, the daemon attempts to restore any pause recorded by an
older Battery Rust version.
History remains under `/data/adb/battery-rust` after uninstall.
