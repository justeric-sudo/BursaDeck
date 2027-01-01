# BursaDeck 0.5.0-beta.1

**Malaysian Stock Monitor & Portfolio Dashboard** by Apogee Technology

BursaDeck is a portable Windows x64 app built in Rust. Track Bursa Malaysia stocks, set price alerts, explore interactive charts with moving averages and monitor portfolio performance.

[Download the latest stable build](https://github.com/justeric-sudo/BursaDeck/releases/latest)

BursaDeck is an independent open-source project. Bursa Malaysia Berhad does not sponsor or endorse it and has no affiliation with the project.

## Try 0.5.0-beta.1

[Download the beta](https://github.com/justeric-sudo/BursaDeck/releases/tag/v0.5.0-beta.1) in a separate writable folder. Keep the stable 0.4.3 folder intact. With both apps closed, copy the stable config folder into the beta folder to try your existing data.

- **Watchlist** — Under Saved stocks, name a new tab and tick In tab beside its stocks. Use the tab strip to switch, rename or delete a tab. All stocks is the shared list. A stock can appear in several tabs with one set of quotes, alerts and holdings. Removing a stock from All stocks removes its memberships.
- **Dashboard** — Select a tab to focus the counters and CSV export. Assign sector labels beside saved stocks in Watchlist and turn on Group by sector to group the rows. A column sort applies within each group. Unassigned stocks remain visible.
- **Portfolio** — The pie chart uses the latest priced holdings, including marked cached or prior values. More than six holdings are shown as the five largest plus a combined slice. Daily P/L uses current shares multiplied by the change from the previous close for the latest refreshed trading date. The date and coverage are shown. Cached rows, prior quotes, older dates and missing previous closes are excluded. This estimate excludes intraday trades, fees and dividends.
- **Alerts** — The last 500 triggers persist with a Malaysia timestamp even after a rule is removed or rearmed.
- **Settings → Backup and restore** — Choose Create backup to write a private JSON file in backups beside the executable. Keep a separate copy. To restore, put a BursaDeck backup in that folder, select Find backups, preview a file and confirm. The app saves a safety copy before replacing settings, stocks, tabs, sectors, portfolio, rules and history. Cache and window placement stay local. These files contain unencrypted financial data.
- **Shortcuts** — Ctrl+1 through Ctrl+6 select Dashboard, Details, Portfolio, Watchlist, Alerts and Settings. Ctrl+Page Up and Ctrl+Page Down cycle watchlist tabs outside text fields.

## Changes in 0.4.3

- **Fit to Watchlist** centers the window on its current monitor and sizes it for your saved stocks and visible columns. Auto spacing adapts to available height. Choose Compact, Standard or Spacious in Settings for fixed row heights.
- The last non-minimized, non-maximized window rectangle is saved to `config/window.json` on normal exit. If a monitor is disconnected, the window is moved into the nearest work area. Remove this file with the app closed to reset placement.
- Double-click a dashboard column divider to fit the displayed values and heading. The chart divider resets its width. Dragging still works.
- **Ctrl+Shift+D** now reports the client area in pixels, fully visible rows on the last dashboard view, and separate counts for icon, notification and other returns. The latest return is reported independently of your manual answer. For a tray test, use the tray icon itself.

## Changes in 0.4.2

The default and saved watchlists now display **RANHILL** for **5272.KL**. Custom aliases and holdings are preserved.

## Changes in 0.4.1

- Nunito is the default typeface. In Settings, choose Inter to restore the previous look or Nunito + Inter to use Inter for dashboard figures.
- The Windows app sizes itself on launch for the 12 default stocks and visible columns. It respects display scaling and taskbar space. Short windows switch to single-line rows. Scroll for oversized lists, wide columns or very small displays. You can still resize the window manually.

## Upgrading from ReelWatch

Version 0.4.0 introduces the BursaDeck name. Exit ReelWatch completely, including the tray icon. Back up your portable folder, then extract the ZIP into that same folder. Keep `config` and `cache` in place so BursaDeck can read your watchlist, portfolio, alerts and preferences. Launch `BursaDeck.exe` and update any shortcuts that pointed to `ReelWatch.exe`. Run only one version at a time.

## Changes in 0.3.0

- **Appearance** — Choose Dark or Light, then pick a standard color or a two-color Pop Art combination. Existing legacy layouts migrate to Light with the saved palette. Green and red price movements remain independent of the interface colors.
- **Refresh** — Choose 15 to 60 seconds in five-second steps beside the countdown or in Settings. Both menus share one saved preference. Older custom values round up to the next option, capped at 60 seconds.
- **Diagnostics** — Press Ctrl+Shift+D to check Windows integration and record manual portfolio and moving average checks. The report excludes holding details.
- **Portfolio** — Choose a watchlist stock, enter whole shares and average cost per share in RM, then save. Saving again replaces the position. Unrealized profit or loss uses the latest available price and excludes fees and dividends. Unpriced holdings are omitted from totals. Check quote dates and cached prices. Clear the holding before removing or changing its stock code.
- **Details** — Switch between candlesticks, line and area by clicking the plot. Toggle MA20, MA50 and MA200 separately and hover to read the values. Each simple average uses a full window of available daily closes, including history before the displayed range.
- **Alerts** — Select a percentage rule for quick ±3% and ±5% presets. You can still enter custom prices or percentages.
- **Watchlist** — Export writes a timestamped JSON file with names and codes only. To merge a list, copy the exported file beside BursaDeck.exe as watchlist.json and click Import watchlist.json. Existing codes are kept. The file limit is 1 MB with up to 200 new stocks per import.
- **Settings** — Startup checks for the latest stable release via api.github.com. Disable this in Settings or check manually. No watchlist or portfolio data is sent to GitHub. Installation is manual.
- **Recovery** — The previous readable settings are backed up to config/settings.bak. Missing or unreadable settings are recovered from that backup when possible. Damaged files are preserved on save. Settings and backups include positions in plain text. Keep the folder private.

## Start on Windows 10 or 11 x64

Extract the Windows portable ZIP once into a writable folder. Open `BursaDeck.exe` directly beside `LICENSE`, `NOTICES.txt` and `README.md`. The Windows portable release and the `windows-portable` Actions artifact both put these files at the ZIP root. GitHub’s source code ZIP is for developers. No setup, Python or API key is required. The app uses a graphics driver with OpenGL support. Check the release notes for the signing status of your build. Run one instance per folder. To upgrade from an earlier BursaDeck version, close the old app and replace BursaDeck.exe in the same folder. Keep your config and cache folders.

## Changes in 0.2.8

The developer panel adds a Test tray restore button and reports actual tray hides, icon activations and confirmed returns separately. A click on an already visible window does not count. Notification clicks and manual answers stay separate. The graphics from 0.2.7 are unchanged.

## Changes in 0.2.7

Removed bloom from all indicators and chart styles. Older settings files still load, and the previous bloom value is ignored.

## Changes in 0.2.6

The watchlist keeps headings visible when you scroll down. Stock names and codes remain visible while scrolling sideways. The developer panel now checks for a completed restore after Windows handles a tray or notification click. The automatic indicator only covers restores observed in the current session.

## Changes in 0.2.5

Click a mini graph or the large Details graph to cycle Line, Area and Candlesticks. The style applies to all graphs and is saved. Clicking elsewhere on a stock row opens Details. Use the Chart button or the style selectors to change the view directly. The selected stock and time range stay in place.


Candles compare each daily close with its open. Wicks show the daily high and low. Hover for exact values. Gray dots mark closes without complete valid candle data. Older caches display a close line until fresh candle data arrives.

## Changes in 0.2.4

The new app icon is embedded. No companion icon file is required. SUNWAY (5211.KL) is added once when loading a watchlist from a previous version. An existing SUNWAY entry keeps its display name. You can remove the stock later and it will stay removed.

## Text clarity

Nunito and Inter Regular and Bold are embedded. The default is Standard (15 points). Settings offers Compact, Standard, Large and Extra large plus a Bold text option. Larger text widens the stock columns. Scroll horizontally to reach remaining columns. Your choices are saved with your existing preferences. The developer report includes the selected text size and bold setting.

## Hidden developer test

1. With the app focused, press Ctrl+Shift+D. Alternatively, double-click the version line at the bottom of Settings.
2. Select Run tests. Allow the two Yahoo checks to finish. These use 8869.KL and MAYBANK regardless of your watchlist. A rate-limit cooldown can skip network checks.
3. Confirm whether graphics look right and the test notification appeared. With minimize-to-tray enabled, select **Test tray restore** and click the BursaDeck system tray icon to restore. Mark anything you did not try as Not checked.
4. Review the report. Choose Copy report and paste into chat, or Save TXT to create a timestamped file beside the executable. Escape returns to the app.

The report contains the app version, Windows build, OpenGL version, UI scale, check results, timings and your answers. It excludes personal paths, usernames, watchlist contents, alert values and raw server responses. Nothing uploads the report. Only share the displayed text or the saved report file.

A successful notification request means Windows accepted the request. It does not prove that a banner appeared. Tray restore observation covers the current app session. A skipped settings or cache file may be normal before first save. The folder check creates, reads and deletes a separate temporary file. No settings are reset.

If the window cannot open, report any startup error text or Windows warning instead. The hidden test cannot check startup blocks before the app runs.

## Appearance and exit

Settings offers Dark and Light. Standard choices include Theme default, Ocean blue, Sage green, Warm sand, Dusty plum and Slate. Pop Art offers Green & Purple, Purple & Green, Pink & Cyan and Orange & Blue. The first color highlights the brand and primary buttons. The second accents the market summary cards and interactive controls. Changes save automatically. Use Exit at the upper right to close the application and stop monitoring. Minimize keeps monitoring active.

## Monitor stocks

- The dashboard starts with 12 Bursa stocks, including Sunway Berhad (SUNWAY, 5211.KL). Use Watchlist to search by name or code, or enter a code directly, including leading zeros. Direct entry accepts a code without checking that it exists. Edit updates the name or symbol. Changing a symbol removes alerts linked to its old code.
- Click a stock name for a daily price chart. Select 1W, 1M, 3M, 6M or 1Y and hover for prices. These ranges use up to 6, 22, 64, 127 or 260 available bars. The 1M line or area color compares the first and last plotted values. Daily price color compares the latest and preceding closes.
- Click a numeric heading to sort. Drag a divider to resize. In Settings you can hide or reorder columns, enable 52-week high and low, change themes or keep the window on top.
- Refresh or F5 starts a check. Space pauses or resumes scheduled checks. S cycles percentage sorting. A check in progress finishes after pausing. Automatic refresh defaults to 30 seconds. Choose 15 to 60 seconds in five-second steps at any time of day. A rate limit pauses quote requests for two minutes.
- Minimize to keep monitoring in the tray. Click the tray icon to restore. Close the window to exit. If tray setup fails, the app keeps normal minimize behavior.
- In Alerts choose an RM price or daily percentage threshold. Each armed rule fires once on a successful current-day quote meeting the condition, even if it was already met when the rule was created. Rearm it manually. Windows notification settings can suppress banners. The Alerts page lists the last 500 saved triggers. Alerts require the app to be running and receiving quotes. Moves between checks may be missed.

## Data and settings

Yahoo Finance receives stock codes and submitted search text through unofficial HTTPS endpoints. Quotes may be delayed, unavailable or rate-limited. The app uses unadjusted MYR daily bars, which may differ from adjusted Python results. A missing open uses the preceding close. Prior marks an older bar used when the newest close is absent. Stale marks cached values or failed updates. Check the Date column before relying on prices. 1W and 1M prices are five and 21 sessions back. A dash means unavailable.

Market status is a clock estimate in Malaysia time, with weekday sessions, lunch, pre-open and editable full-day closures. The default closure list covers late December 2026 and 2027. Some dates are provisional. It does not detect halts, special half days or emergency changes. Update the dates under Settings when needed.

- Bursa trading manual — https://www.bursamalaysia.com/sites/5d809dcf39fba22790cad230/assets/65e1a47ccd34aaccd96e5ef0/POs_Trading_Manual_v36_4_March_2024.pdf
- Holiday calendar — https://tradingcalendars.com/calendars/XKLS.TRADE/2027

Settings, watchlist and alert rules are stored together in config/settings.json after changes. Cache data is in cache/prices.json. Export CSV writes the selected tab, including rows hidden by the text filter, beside the executable. Copy the folder to move settings. Close the app before editing files manually. No sample quotes are bundled.

## Source build and verification

Built with Rust 1.92 and eframe 0.31.1. On Windows x64 with the Rust toolchain and native linker and Windows SDK rc.exe on PATH, run `cargo build --locked --release`. For Linux cross-compilation use MinGW-w64 with windres (set RC_CC=cpp if required) and add `--target x86_64-pc-windows-gnu`. The source includes Cargo.lock and dependency notices.

Run `cargo test --locked` for offline tests. For the optional feed test, set QUOTES to a folder of Yahoo chart JSON responses named by symbol (e.g. 8869.KL), then run `cargo test --locked -- --include-ignored`. The suite includes 34 offline tests and one optional feed test. The UI tests render egui frames without a Windows desktop. Native Windows network, tray, notifications and GPU presentation were not exercised.

## Automatic publishing

Push a higher package version to main with Cargo.lock updated. Run the tests before pushing and update the README and third-party notices for the release. The Windows workflow compares the package versions before and after the push. A numbered beta such as 0.3.0-beta.3 publishes as a prerelease. A stable version such as 0.3.0 publishes as a normal release. The version comparison uses numeric components. No special commit message is required.

Pull requests, unchanged versions, downgrades and forced pushes do not publish automatically. Run the workflow manually on main with Publish checked to retry a missing release. Existing tags are left untouched. The publish job verifies the checksum of the ZIP from the Windows test job and checks the published assets and channel.

## Code signing policy

Version 0.5.0-beta.1 is **unsigned**. The maintainer [justeric-sudo](https://github.com/justeric-sudo) is responsible for authoring, reviewing external changes and approving any future signing requests. Only BursaDeck.exe built from reviewed project source may be submitted. The SignPath Foundation application has been submitted. Signing remains disabled pending approval and configuration.

For releases that explicitly confirm a Foundation signature, the following attribution applies. Free code signing provided by [SignPath.io](https://about.signpath.io), certificate by [SignPath Foundation](https://signpath.org).

### Activation after approval

1. Enable MFA for the maintainer on GitHub and SignPath. Restrict signing to the Windows portable workflow on main and require manual release approval. Configure the default SignPath ZIP artifact to sign only BursaDeck.exe with product name BursaDeck and matching product and file versions.
2. In GitHub Actions settings, store the submitter token as the secret `SIGNPATH_API_TOKEN`. Set repository variables `SIGNPATH_ORGANIZATION_ID`, `SIGNPATH_PROJECT_SLUG`, `SIGNPATH_SIGNING_POLICY_SLUG` and `SIGNPATH_CERT_THUMBPRINT` (the approved signing certificate’s 40 hexadecimal thumbprint characters without spaces).
3. Set `SIGNPATH_ENABLED` to `true` last. Test with a new numbered beta. Inspect the source revision and artifact before approving the pending request in SignPath within two hours. A failed signing request or verification stops publication. Update the expected certificate thumbprint when the certificate rotates.
4. Confirm the signature on the extracted executable and check its timestamp, publisher and version. The workflow computes the ZIP checksum after signing. Existing releases stay unchanged.

### Privacy and removal

BursaDeck requests price history for watchlist symbols and sends typed searches to [Yahoo Finance](https://legal.yahoo.com/us/en/yahoo/privacy/index.html). Developer tests request fixed sample symbols. Startup update checks contact [GitHub](https://docs.github.com/en/site-policy/privacy-policies/github-general-privacy-statement) for the latest release. You can disable startup checks in Settings. These services receive normal connection details including your IP address. Portfolio quantities and cost bases stay in local files. Diagnostics are copied or saved only on request.

To remove the app, exit it and delete its portable folder after saving any settings or exports you want to keep.

## Packaging and signing

With PowerShell 7.3 or later, Rust for x64 MSVC, Visual Studio C++ Build Tools and the Windows SDK, run `./scripts/Build-Windows.ps1`. It runs the offline tests and creates a portable ZIP and SHA256SUMS.txt under target/dist. The default package is unsigned.

For a signed local build, pass `-CertificateThumbprint` and `-TimestampUrl` with your own code-signing certificate in the current user's Windows certificate store and your provider's timestamp service. The script requires a valid signature and timestamp before packaging. Keep private keys and passwords out of the repository. Verify the extracted executable with `Get-AuthenticodeSignature .\BursaDeck.exe`.

## License

Original BursaDeck code is distributed under the [MIT License](LICENSE). [Nunito](fonts/Nunito-OFL.txt) and [Inter](fonts/OFL.txt) are distributed under the SIL Open Font License. Third-party components retain their respective licenses in [NOTICES.txt](NOTICES.txt). No market data rights are granted by the software license.
