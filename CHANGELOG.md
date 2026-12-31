# Changelog

## 0.21.63

- Separate HTTP handling from sensor sampling.
- Serve compact 24-hour dashboard history and avoid redundant chart rendering.
- Refresh session and forecast snapshots on status changes or every 15 seconds.

## 0.21.62

- Recover completed charging sessions with brief current sign reversals when the charge counter corroborates continuity.

## 0.21.61

- Validate short charging measurement gaps using charge counter changes.
- Re-evaluate completed charging history and display excluded session reasons.

## 0.21.60

- Allow password-free dashboard access from private LAN addresses.
- Keep settings changes and module updates restricted to localhost.

## 0.21.59

- Estimate Screen On and Screen Off time from matching historical charging or discharging data.
- Label historical screen estimates as low confidence and prefer current-session data when sufficient.

## 0.21.58

- Ignore duplicate samples immediately after restoring a charging session.
- Preserve restored progress without marking the session interrupted.

## 0.21.57

- Restore an ongoing charging session from continuous history after daemon restart.
- Validate historical samples before restoring and skip the restart gap.

## 0.21.56

- Preserve charging session starts across brief current reversals and missing readings.
- Log session reset reasons and avoid integrating across measurement gaps.

## 0.21.55

- Weight battery health estimates by charging coverage and counter cross-checks.
- Flag stagnant or mismatched counters and interrupted measurements.
- Show session quality and exclusion reasons in the health chart.

## 0.21.54

- Refresh Time Remaining and Current Session every second on active pages.
- Remove average battery power from the dashboard session card.
- Change the charger card title based on charging status.

## 0.21.53

- Provide early time-remaining estimates from prior sessions or recent trends with low confidence.
- Switch to the current session estimate when enough data is available.

## 0.21.52

- Load Battery Health automatically on the dashboard and refresh it every 60 seconds.

## 0.21.51

- Use empty future space on the Battery Info timeline and align the Now label with the end of observed history.

## 0.21.50

- Show dashed battery forecasts in the Battery Info sparkline and status timeline.
- Keep 24-hour Used and Charged totals based on observed data.

## 0.21.49

- Poll dashboard data according to the active page and pause polling in hidden tabs.
- Compute daily totals and group history sessions in the daemon.
- Include session summaries and chart data in the history groups API.

## 0.21.48

- Fix duplicate JavaScript declaration that prevented the dashboard from loading.
- Check dashboard JavaScript syntax before building releases.

## 0.21.47

- Collect live battery and USB power samples in the daemon's RAM buffer.
- Serve aggregated metric chart series from the daemon for supported time ranges.

## 0.21.46

- Fix the forecast API timestamp to return a valid numeric JSON value.
- Add a regression check for the forecast timestamp.

## 0.21.45

- Calculate charging phase trends, sensor smoothing and efficiency in the daemon.
- Serve daily activity totals and sensor summaries from the daemon.

## 0.21.44

- Calculate battery forecasts and current session statistics in the background daemon.
- Serve forecast and session summaries to the dashboard through local APIs.

## 0.21.43

- Remove the Battery Info chart area fill to match the page background.
- Refine battery status colors and icons, active period controls, and detail layout.

## 0.21.42

- Project charging and discharging in dashboard and detail line/bar charts when recent samples suffice.
- Account for slower charging above 80% using observed rates or a bounded fallback.
- Remove the Battery level history panel wrapper and redundant navigation links.

## 0.21.41

- Align Battery Info chart and activity timelines on a shared time axis.
- Show synchronized markers when selecting a chart point.
- Refine charging shading, chart interpolation, period controls and status badge.
- Show discharge forecasts when sufficient recent samples exist.

## 0.21.40

- Match charging speed and status badge heights.
- Color charging and discharging badges and align percentage color with the battery ring.
- Preserve visibility of short timeline segments.

## 0.21.39

- Preserve the status label CSS class during live dashboard updates.

## 0.21.38

- Set a consistent line height and vertical alignment for the battery status badge.

## 0.21.37

- Center the Battery Info status badge elements and adjust the text baseline.

## 0.21.36

- Enlarge watt digits and W in the notification icon.
- Adjust the vertical position of the Battery Info status badge text.

## 0.21.35

- Draw notification watt values above a smaller W in the status bar icon.
- Compact the Battery Info status badge.

## 0.21.34

- Use rounded strokes in the Battery Info detail chart.
- Color the battery ring blue when discharging.
- Subdue Learning labels in time estimates.

## 0.21.33

- Align the battery status badge icon, text and chevron.
- Add chart shading and four time labels to Battery Info details.
- Group activity timeline segments and clarify time estimates with dividers and help.

## 0.21.32

- Remove the redundant Battery details link; the status badge still opens the detail page.
- Remove Current readings from Battery Info details.

## 0.21.31

- Keep efficiency and temperature in Battery Info.
- Reduce the percentage ring and group timeline segments.
- Replace Explore battery chart with a link to Battery details.
- Remove redundant charging text.

## 0.21.30

- Arrange Battery Info with a percentage ring, compact line/bar chart, and status badges.
- Add a wave divider, 24-hour totals, activity timeline and legend.
- Keep the full interactive chart available through Explore battery chart.
- Show Time to full while charging in Battery Info details.

## 0.21.29

- Add line and bar controls to the Battery Info detail chart.
- Add time labels to the detail chart.

## 0.21.28

- Add a dedicated Battery Info detail page with interactive history and activity timelines.
- Show remaining time estimates and observed hourly battery change.
- Place 24-hour used and charged totals below the dashboard chart.
- Add charging speed badges and simplify the disconnected label.

## 0.21.27

- Keep polling until the active version matches the requested update.
- Refresh after verified activation, with a timeout warning if activation remains unverified.

## 0.21.26

- Remove duplicate Live USB Input readings from Charger Information.
- Remove the Back to dashboard link from Charger Information.

## 0.21.25

- Verify the active version after installation and refresh the dashboard automatically.
- Restore recent live power samples from browser storage after reload.
- Smooth charging efficiency over up to ten samples.

## 0.21.24

- Show estimated charging efficiency above temperature in Battery Info.
- Hide the USB sensor source label when live readings are available.
- Align both power charts with the bottom edge of their cards.

## 0.21.23

- Add a live USB power graph to Charging Power.
- Show USB current and voltage as compact badges matching Battery Power.

## 0.21.22

- Keep Charging Power visible when USB is disconnected, with an offline indicator.
- Move live USB measurements and reported charger limits into Charger Information.
- Distinguish unavailable USB status from confirmed disconnection.

## 0.21.21

- Read live USB input current and voltage from kernel sensors.
- Show estimated USB input power and retain Android charger power limits separately.
- Display unavailable when USB input sensors are missing.

## 0.21.20

- Show battery current and voltage in Battery Power.
- Replace Electric Current with Charging Power and hide it when not charging.
- Keep charger information in Charging Power and battery session metrics in Current Session.

## 0.21.19

- Show Android-reported maximum charger current and voltage in Current Session while charging.
- Keep battery current and voltage separate from charger limits.

## 0.21.18

- Show Android charging labels in Battery Info.
- Display reported maximum charger power and average battery power in Current Session.
- Hide charger information while discharging.

## 0.21.17

- Prefer Android SystemUI charging speed, refreshed every 60 seconds.
- Keep battery-side watt estimates separate and fall back to power-based speed when Android status is unavailable.

## 0.21.16

- Prefer charging-session health estimates at moderate or higher confidence.
- Keep kernel capacity as a fallback while learning and show the selected source.

## 0.21.15

- Add a Battery Health dashboard badge, capacity bar, status and estimate source.
- Read the running version locally when Settings opens, independently of GitHub checks.

## 0.21.14

- Add update checks and installation controls in Settings.
- Verify release ZIPs with Ed25519 signatures and SHA-256 before Magisk installation.
- Show update job status and provide a signed-release workflow.

## 0.21.13

- Redesign Current Session with used/charged percentage, estimated mAh, duration and rate.
- Add a compact screen-on/off time bar and duration labels.

## 0.21.12

- Move current and power range labels above their charts to prevent overlap.
- Smooth chart curves while retaining original values for selected points.

## 0.21.11

- Smooth Electric Current and Battery Power card graphs with curved lines and subtle area fills.
- Remove graph grid lines and extend plots across the cards.

## 0.21.10

- Combine battery chart lines into SVG paths and skip rendering the hidden chart.
- Refresh live dashboard readings every second and RAM usage every 5 seconds.
- Refresh history every 30 seconds and keep health updates at 60 seconds.
- Replace the History refresh button with an updated-time indicator beside the heading.

## 0.21.9

- Remove the separate Live measurements section.
- Arrange remaining time and health on the left, with current, power and session on the right.

## 0.21.8

- Show voltage and temperature in Battery Info.
- Place Electric Current and Battery Power cards above Current Session.
- Align remaining time and battery health, and show the session percentage change.

## 0.21.7

- Make Battery Info compact with a status icon and a link to battery details.
- Add chart icons to reveal line and bar history views on demand.
- Keep power, current and temperature beside the battery indicator.

## 0.21.6

- Combine the battery history chart and its controls with the Battery Info card.
- Move RAM usage into the header with a link to memory details.

## 0.21.5

- Arrange the dashboard battery info, remaining time, health and current session cards in a Battery Guru-inspired layout.
- Add a circular battery level indicator and move RAM usage below live measurements.
- Make summary grid backgrounds transparent between cards.

## 0.21.4

- Record history every 15 seconds while sampling sensors every second.
- Add charging-session power, temperature and battery-level rate statistics.
- Cross-check integrated charge against the battery charge counter when available.
- Show session details and counter comparisons in the dashboard.

## 0.21.3

- Consolidate dashboard styling into Tailwind v4 theme tokens and components.
- Refine temperature, current and power cards with distinct chart colors.
- Show watt and voltage alongside current, and add average/minimum/maximum detail statistics.

## 0.21.2

- Fix detail chart markers and value/time readouts.
- Preserve selected live chart samples across automatic refreshes.

## 0.21.1

- Refresh the dashboard with dark panels and a gradient battery chart.
- Add touch markers and time/value readouts to battery and measurement charts.
- Remove the Android home-screen widget and automatic battery, temperature and charger alerts.
- Keep the live power notification and its appearance settings.

## 0.21.0

- Add Since unplug and Since charging chart periods.
- Show total, screen-on and screen-off time estimates.
- Add history session gap preferences.
- Add notification icon appearance options and Android channel settings access.
- Add a home-screen battery widget with periodic refresh.

## 0.20.4

- Validate battery power readings and keep the power chart scale at or above zero.
- Break metric chart lines across missing readings and long recording gaps.

## 0.20.3

- Move kernel charging phase and battery readings to the battery details page.
- Place live power, current and temperature charts inside their measurement cards.

## 0.20.2

- Estimate charging speed from the last 10 battery power samples.
- Show the kernel charging phase separately from the speed estimate.

## 0.20.1

- Fit live charts to card width from the first samples and add range labels with units.

## 0.20.0

- Add configurable notification refresh and record charging status changes.
- Add screen and charging timelines, live power chart, screen-based estimates and CSV history export/restore.

## 0.19.0

- Add charging speed badges using kernel charge type or estimated battery-side power.

## 0.18.1

- Group battery bars into 15-minute intervals.
- Estimate time to full from recent charging trends and clarify health learning and durations.

## 0.18.0

- Add 24-hour charge and usage totals and selectable chart styles.
- Show screen-state session rates, discharge projections and health confidence explanations.

## 0.17.3

- Distinguish charging, discharging, and other battery states in the 24-hour chart.

## 0.17.2

- Adapt measurement chart axis precision to the displayed range.

## 0.17.1

- Expand the remaining-time card across the dashboard.
- Show unclassified screen time and label measurement chart axes.

## 0.17.0

- Add current session details, including approximate screen time and discharge rate.
- Add interactive current, temperature, voltage and power charts with range and statistics.
- Show design capacity on the health page.

## 0.16.3

- Move notification preferences into Settings and redirect old notification links.

## 0.16.2

- Remove redundant dashboard link labels while keeping cards tappable.

## 0.16.1

- Open daemon memory details from the RAM card and show RSS, PSS and peak RSS.
- Use the full Notifications label in navigation.

## 0.16.0

- Add local notification preferences for live power and battery alerts.
- Make dashboard cards open related pages and adjust mobile navigation.

## 0.15.4

- Show the watt number and W together on one line in the notification icon.

## 0.15.3

- Use the full notification icon area for the watt number. The unit remains in the notification text.

## 0.15.2

- Enlarge the watt value in the notification small icon and place W below it.

## 0.15.1

- Style the learning progress bar for mobile browsers.
- Correct the empty chart message to describe the 20-point, five-minute minimum.

## 0.15.0

- Show learning progress and consistency-based confidence for battery health.
- Require 20 percentage points and five minutes for new capacity samples.
- Exclude inconsistent estimates from the weighted average and timestamp new samples.
- Preserve older samples without timestamps.

## 0.14.2

- Align History disclosure arrows with session titles on mobile.

## 0.14.1

- Separate session titles, dates and observed durations in History.
- Label short observations and add percentage and time axes to session charts.

## 0.14.0

- Group recorded history into charging and discharging sessions with filters.
- Expand sessions to view observed duration, average measurements and percentage charts.
- Include the previous rotated history file in history responses.

## 0.13.1

- Remove unused chart space before the first accepted session.
- Clarify health estimate status and remove the repeated heading.

## 0.13.0

- Show accepted charging-session capacity samples and their weighted estimate in Battery Health.
- Add interactive points with session capacity and percentage increase.

## 0.12.2

- Compact the live measurement cards into a responsive grid.
- Hide unused chart message space.

## 0.12.1

- Highlight the active navigation page and compact the dashboard chart for phones.

## 0.12.0

- Separate Dashboard, Battery Health, History and Settings views.
- Add battery power and a recent-discharge time estimate to the dashboard.
- Move design capacity configuration to Settings.

## 0.11.0

- Estimate capacity from integrated battery current across partial charging sessions.
- Show session count, coverage, heuristic confidence and estimated health on the dashboard.

## 0.10.2

- Accept browser form submissions with a charset parameter when saving design capacity.

## 0.10.1

- Allow setting design capacity in mAh from the local dashboard.
- Persist the value on the device and use it for the health estimate.

## 0.10.0

- Add Battery Health status, cycle count and full capacity to the dashboard.
- Estimate capacity health only when the kernel reports design capacity.

## 0.9.5

- Remove charging control and its dashboard instructions.
- Restore a pause recorded by older versions on upgrade.

## 0.9.4

- Give battery percentage and RAM Usage separate dashboard cards.
- Keep RAM Usage limited to the Battery Rust daemon's RSS.

## 0.9.3

- Display temperature, current and voltage in separate responsive metric cards.

## 0.9.2

- Declare UTF-8 in HTML and HTTP responses to fix dashboard symbols.

## 0.9.1

- Place Battery Rust RSS beside the battery percentage in the dashboard.

## 0.9.0

- Restyle the responsive dashboard with locally compiled Tailwind CSS.
- Embed the stylesheet in the Rust daemon for offline access.

## 0.8.2

- Show only Battery Rust daemon RSS in the dashboard memory section.
- Remove system RAM and swap collection from the RAM endpoint.

## 0.8.1

- Detach a worker that waits for Magisk's staging marker and installer cleanup.
- Log activation failures and leave the staged update available for manual Action.

## 0.8.0

- Promote staged modules to the active Magisk directory after installation.
- Verify copied files and restore the previous module if daemon startup fails.
- Clear the matching staged update only after successful activation.

## 0.7.0

- Add system RAM usage, available memory, swap and daemon RSS to the dashboard.
- Read memory counters from procfs through the local RAM endpoint.

## 0.6.1

- Skip reinstalling an identical companion APK at boot.
- Log package installation failures without interrupting the daemon.

## 0.6.0

- Replace raw battery history with a touchable percentage chart.
- Distinguish charging and discharging by color and refresh every minute.

## 0.5.1

- Fix companion installation on ROMs that reject streamed APK installation.
- Use the Magisk Action button to apply staged updates without reboot.
- Remove the unreliable automatic installer hook.

## 0.5.0

- Add a manual live-apply script for staged Magisk updates.
- The Action button applies a staged update when available.

## 0.4.0

- Show battery-side watts in an ongoing notification icon.
- Display current and voltage while charging and discharging, refreshed every 15 seconds.

## 0.3.0

- Add Android companion for notification permissions, alerts and dashboard access.
- Install the companion at boot from the Magisk module.

## 0.2.0

- Add Android notifications for low and high battery, heat, and charger changes.
- Use thresholds with hysteresis to avoid repeated alerts.

## 0.1.0

- Initial X00TD battery monitor and local dashboard.
- Optional charging control remains disabled by default.
- Add Magisk update metadata.
