# Calendar Widget

A fast, lightweight desktop agenda for Windows 11, inspired by the Windows
*Calendar Companion* panel and the native Windows 11 look of apps such as Argus.

<p align="center"><img src="preview.jpg" alt="Calendar Widget" width="360"></p>

* **One `.exe`** of about 12 MB (11 MB for ARM64). It needs no installer and no runtime, and it only uses DLLs that ship with Windows.
* **Fast.** The window is up in about a second, and cached events are shown immediately. Animations run at the
  monitor's refresh rate (Direct3D 12). It uses no CPU while idle: it redraws only on input, when new sync results
  arrive, and once a minute (once a second if the header clock shows seconds).
* **Calendars:** Google Calendar, Outlook / Microsoft 365, iCloud, any CalDAV server
  (Nextcloud, Fastmail, Yahoo, mailbox.org, Zoho, GMX, Yandex, Radicale, Baïkal…),
  and ICS / webcal subscriptions or local `.ics` files.
* **Multilingual:** 29 languages. The default follows the Windows display language.
* **Native feel:** Segoe UI and Segoe Fluent icons, the Windows accent color (or one of your choice), the light
  or dark theme, rounded corners on Windows 11, a tray icon and native notifications.

> Built and tested on **Windows 11**. Windows 10 has not been tested, so it may or may not work there.

## Features

* A month grid with colored dots for each calendar. Click a day to jump the agenda to it.
  ISO **week numbers** can be shown next to it (**Settings → Appearance**).
* **Week and day views** on a time scale (switch next to the month title): free slots and overlapping
  meetings are visible at a glance; overlapping events sit side by side. Click a day header to open that day,
  double-click (or right-click) an empty slot to create an event at that time. The choice is remembered.
* An agenda for the next *N* days with all-day events, multi-day events, a **Now** badge and an **in 15 min** badge.
* **Several calendars at once.** With more than one visible calendar, each event shows the calendar's name
  in its color, so personal and work events are easy to tell apart. Click a calendar's color dot in
  **Settings** to give it your own color; the first swatch goes back to the provider's color.
* **Public holidays** for 55 countries, added like an account (no sign-in): names are in the app's language
  where Google translates that country's calendar, otherwise in English.
* A **Join** button for Teams, Google Meet, Zoom, Webex, Jitsi and similar links. Add your own services
  (BigBlueButton, Nextcloud Talk…) as a comma-separated list of domains in
  **Settings → Online meetings → Meeting services**.
* **Edit and delete events** in CalDAV and iCloud calendars from the event details. Only the time, title,
  location, description and repeat rule are rewritten; attendees, alarms and other properties are kept, and a change
  made elsewhere in the meantime is detected (ETag) instead of being overwritten.
  **Google and Microsoft** events can be edited and deleted too; only the changed fields are sent.
  **Recurring events**: when you edit or delete one, the widget asks whether to change **only this event**
  or **all events in the series**. On CalDAV/iCloud a single occurrence becomes an exception
  (`RECURRENCE-ID`) and a deleted one an `EXDATE`; a series edit moves every occurrence by the same
  wall-clock shift and keeps the event's time zone and exceptions.
* **Repeat**: new events can repeat every day, on weekdays, every week, month or year. Recurring CalDAV
  events are written with your local time zone (with a `VTIMEZONE`), so they stay at the same local time
  across daylight-saving changes. Editing a series can change or remove its rule; complex rules made in
  other apps are kept as they are.
* Click an event to see its details: time, calendar, location, description, Join and Open in browser.
* **Create events.** Right-click a day (or use **+**, or `Ctrl+N`) to add an event with a title, start and end,
  location, description, a repeat rule, a reminder and an online meeting: Google Meet or Teams (created by the provider), a Jitsi room, or any link.
* **Reminders.** An optional Windows notification at the start of each event, or 5–30 minutes before.
  Click it to open the event. Its **Join** button opens the meeting.
* **Event reminders from the calendar** (iCloud/CalDAV alarms, Google and Outlook reminders) are shown as
  notifications too, e.g. "2 days before". They can be set when creating or editing an event, and are
  saved in the calendar, so your phone reminds you as well.
* **All-day events of the day:** the first time the widget runs on a new day (or when the day changes while
  it runs), one notification lists today's all-day events, such as birthdays, holidays or vacations.
* A **global shortcut** to show or hide the widget (default `Win+Alt+C`, configurable).
* Optional: **clicking the taskbar clock opens this widget** instead of the Windows calendar flyout,
  on the monitor whose clock was clicked.
* **Offline:** without a connection the widget keeps showing the last synced events, with
  "No connection · data from 11:20" in the footer and a red warning icon (hover it for details), and retries every minute.
* An optional clock in the header, with or without seconds.
* A tray icon. Left-click it to show or hide the widget. Its menu has Refresh, Settings and Quit.
  Closing the window hides it to the tray (optional). It can start with Windows hidden in the tray.
* Keep on top, an optional taskbar button, a borderless window that you can drag and resize, and a button that
  puts it back in its default place.
* Settings for the first day of the week and the 12 or 24-hour clock. Both follow the regional settings by default.
* **Export / import settings** to a JSON file (**Settings → Backup**), e.g. to move to another PC.
  Passwords and sign-ins are never written to the file: importing adds the ICS and holiday subscriptions
  and keeps accounts already set up; accounts that need a password or sign-in are listed to be added again.
  On the same PC (where the credentials still exist) everything comes back.
* **Update check:** once a day the widget asks the project's GitHub Releases whether a newer version exists
  and shows a download icon in the footer and a link in **Settings → About**. It never downloads or
  installs anything by itself; it can be turned off.

### Keyboard

| Key | Action |
| --- | --- |
| `Win+Alt+C` | Show / hide from anywhere (configurable) |
| `Esc` | Hide (or go back from other pages) |
| `Ctrl+N` | New event on the selected day |
| `F5` / `Ctrl+R` | Sync now |
| `Alt+←` / `Alt+→` | Previous / next month (week, day in those views) |
| `Alt+Home` | Go to today |

## Adding accounts

Click **Add account** and choose a service.

| Service | What you need |
| --- | --- |
| Google Calendar | Sign in with the browser. This needs an OAuth client ID; see the section below. |
| Outlook / Microsoft 365 | Sign in with the browser. This needs an OAuth client ID; see the section below. |
| iCloud | Your Apple ID and an **app-specific password** (account.apple.com → Sign-In and Security). |
| CalDAV | The server URL, a username and a password. Pick a preset or enter any URL; discovery is automatic. |
| ICS | An `https://` or `webcal://` link, or the path to a local `.ics` file. |
| Public holidays | Just the country (your Windows region is preselected). Uses Google's public holiday feeds. |

### Creating events

New events can be added to Google, Outlook / Microsoft 365, iCloud and CalDAV calendars you can write to.
ICS subscriptions are read-only.

* **Online meetings:** *Google Meet* and *Microsoft Teams* links are created by the provider (Teams needs a
  work or school account; for personal accounts the event is created without a meeting). *Jitsi Meet*
  creates a room link on one of the servers listed in **Settings → Online meetings → Jitsi Meet servers**
  (each server is its own option; `meet.jit.si` if the list is empty). Links are stored in the location and the
  description, so every calendar app can open them.

### Taskbar clock

With **Settings → Open when the taskbar clock is clicked**, clicking the clock opens the widget instead of the
Windows calendar flyout, on the monitor whose clock was clicked. A fullscreen app covering the taskbar is never
affected, nothing in the system is changed, and the option is gone as soon as you turn it off or quit the widget.

### OAuth client IDs (Google and Microsoft)

Google and Microsoft require every app that reads calendars to have its own registered client ID.
You can paste yours in **Settings → Developer credentials**, or bake it into the build (see below).

## Privacy and storage

All data lives in `%APPDATA%\CalendarWidget`:

| File | Contents |
| --- | --- |
| `config.json` | Settings and the account list. It holds no secrets. |
| `secrets.bin` | Tokens and passwords, encrypted with **Windows DPAPI**. Only your Windows user can decrypt it. |
| `cache.json` | The last synced events, so the widget fills instantly on start (and while offline). |
| `log.txt` | A short log of meaningful events only: start, account added/removed, sync failures and recovery, going offline, event changes, crashes. No event contents. Capped at 256 KB (one older copy is kept as `log.old.txt`). |

The widget sends nothing anywhere except to the calendar servers you add and, if the update check is on,
one anonymous request a day to `api.github.com` for the latest release.

## Building

You need Rust (stable) and either the GNU or the MSVC toolchain.

```powershell
# GNU toolchain: needs MinGW-w64 (for example `winget install BrechtSanders.WinLibs.POSIX.UCRT`)
.\build.ps1                    # → dist\calendar-widget.exe
```

The build scripts also replace local folder paths in the `.exe` (`--remap-path-prefix`), so a release
build carries no paths from the machine it was built on.

**Windows on ARM (ARM64)** can be cross-built on an ordinary x64 PC with
[llvm-mingw](https://github.com/mstorsjo/llvm-mingw/releases) (the `ucrt-x86_64` zip, unpacked into
`%LOCALAPPDATA%`); the result only needs system DLLs:

```powershell
rustup target add aarch64-pc-windows-gnullvm
.\build-arm64.ps1              # → dist\calendar-widget-arm64.exe
```

To run a second, separate copy while developing (for example with a test config), give it its own profile:

```powershell
$env:APPDATA = "C:\temp\cw-test"; $env:CALENDAR_WIDGET_PROFILE = "test"; .\target\release\calendar-widget.exe
```

To ship a build that works out of the box for Google and Microsoft, set the client IDs at compile time:

```powershell
$env:CW_GOOGLE_CLIENT_ID     = "...apps.googleusercontent.com"
$env:CW_GOOGLE_CLIENT_SECRET = "..."
$env:CW_MICROSOFT_CLIENT_ID  = "00000000-0000-0000-0000-000000000000"
cargo build --release
```

Values typed in Settings always override the built-in ones.

### Update check

The widget checks <https://github.com/arentheme/calendar-widget/releases> for a newer version.

## Architecture

```
src/
  main.rs         window setup (Direct3D 12), single-instance check, position restore
  app/            UI: mod.rs (state, frame loop), main_view.rs (header, month grid, agenda),
                  timeline.rs (week/day views), event_form.rs (new/edit event), details.rs,
                  settings.rs, accounts.rs, widgets.rs
  theme.rs        palette, accent color, system fonts, Segoe icon glyphs
  i18n.rs         UI strings of the first 9 languages (one row per key) and date formatting
  i18n/           one file per later language: an exhaustive match over the keys + date words
  sync.rs         background worker: periodic and on-demand sync, one thread per account
  providers/      google.rs · microsoft.rs · caldav.rs (also iCloud) · ics.rs · ics_edit.rs (rewrites VEVENTs: occurrences, series)
  ical.rs         tolerant RFC 5545 parser: time zones (IANA and Windows names), RRULE, EXDATE, overrides
  oauth.rs        PKCE and the loopback redirect, plus token refresh
  guide.rs        the OAuth setup guide as a PDF (tiny built-in PDF writer)
  applog.rs       the small log file (log.txt) and the panic hook
  config.rs       persisted settings, DPAPI-encrypted secrets, event cache
  backup.rs       settings export / import (no secrets)
  holidays.rs     public holiday feeds per country
  update.rs       GitHub Releases update check
  platform.rs     Win32: DPAPI, registry, DWM corners, locale, window control
  shell.rs        global shortcut and the taskbar-clock mouse hook
  notify.rs       reminder scheduler and Windows toast notifications
  tray.rs, icon.rs, model.rs, net.rs
assets/           app icon and provider logos (SVG)
```

The UI is immediate-mode ([egui](https://github.com/emilk/egui)), rendered with wgpu on Direct3D 12.
Networking uses `ureq` with Windows SChannel TLS, so no OpenSSL is needed.
Recurring events are expanded by the servers for Google and Microsoft, and locally with the
[`rrule`](https://crates.io/crates/rrule) crate for CalDAV and ICS.

## Disclaimer

This project is provided **as is**, without any warranty. There is no promise that bugs will be fixed or
features added, but you are welcome to [open an issue](https://github.com/arentheme/calendar-widget/issues),
and it may get fixed.

## License

[MIT](LICENSE)
