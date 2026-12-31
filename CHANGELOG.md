# Changelog

All notable changes to this project will be documented in this file.

## 0.13.0 - 2026-12-31

### Added

- Search page. The search modal was replaced by a dedicated page, improved to also search the content of entries. ([#208](https://github.com/a-chacon/chaski-app/pull/208)) by @a-chacon

### Changed

- Google Reader API client reworked to work with Miniflux (token sent as form field in POST requests, quickadd as POST). ([#207](https://github.com/a-chacon/chaski-app/pull/207)) by @a-chacon
- Removed non-free fonts (Arial, Times New Roman, Tisa Sans Pro, Georgia, Trajan Pro, Bookerly, Apple Garamond, Baskerville and Assassin$). Only freely licensed fonts remain. ([#204](https://github.com/a-chacon/chaski-app/pull/204)) by @a-chacon

### Fixed

- OPML files can be selected in the file picker on Android. ([#206](https://github.com/a-chacon/chaski-app/pull/206)) by @a-chacon
- Feed finder loads favicons from the API instead of Google, so no sites are sent to Google. ([#205](https://github.com/a-chacon/chaski-app/pull/205)) by @a-chacon
- The entry list stays in sync with the article page, and opened articles are marked as read in the list. ([#203](https://github.com/a-chacon/chaski-app/pull/203)) by @VSK-18
- Native dialogs match the selected theme. ([#157](https://github.com/a-chacon/chaski-app/pull/157)) by @pguridi

## 0.12.1 - 2026-12-26

### Changed

- Removed the default feeds from new local accounts. ([#196](https://github.com/a-chacon/chaski-app/pull/196)) by @a-chacon
- Removed the Tally feedback form. by @a-chacon

### Fixed

- Full articles included in feed descriptions are now shown. ([#179](https://github.com/a-chacon/chaski-app/pull/179)) by @pguridi
- RSS discovery now uses feed-reader headers to avoid bot-block HTML responses and request RSS/Atom content more explicitly. ([#195](https://github.com/a-chacon/chaski-app/pull/195)) by @a-chacon

## 0.12.0 - 2026-12-24

### Added

- Option to hide feeds without new entries. ([#191](https://github.com/a-chacon/chaski-app/pull/191)) by @a-chacon

### Changed

- Set a stricter content security policy and narrowed app permissions. by @pguridi
- Keep article styles inside the article content. by @pguridi
- Simplified feedback form. by @pguridi
- Account edit forms no longer prefill usernames from stored login data. by @pguridi
- Adjusted popups and modals size for the mobile version. ([#190](https://github.com/a-chacon/chaski-app/pull/190)) by @a-chacon

### Fixed

- Google Reader account login no longer sends credentials in the URL or stores them after getting a token. Stored account credentials are removed with a secure migration and database cleanup. ([#193](https://github.com/a-chacon/chaski-app/pull/193)) by @pguridi
- Full-text search works with single quotes, double quotes, and text that looks like SQL or FTS5 syntax. ([#192](https://github.com/a-chacon/chaski-app/pull/192)) by @pguridi
- Image map links open in the browser. by @pguridi
- Keyboard shortcuts keep working while a switch or slider has focus. ([#175](https://github.com/a-chacon/chaski-app/pull/175)) by @pguridi
- The window reopens from the Dock on macOS. ([#151](https://github.com/a-chacon/chaski-app/pull/151)) by @pguridi
- Modifier keys are shown and recorded correctly on macOS. ([#149](https://github.com/a-chacon/chaski-app/pull/149)) by @pguridi

## 0.11.0 - 2026-12-21

### Added

- Follow system theme option, and fix for the borderless window problem. ([#138](https://github.com/a-chacon/chaski-app/pull/138)) by @a-chacon
- Setting to toggle the unread entries counter in the sidebar. ([#134](https://github.com/a-chacon/chaski-app/pull/134)) by @a-chacon
- Pull up to go back on the entry view. ([#136](https://github.com/a-chacon/chaski-app/pull/136)) by @a-chacon
- Option to start minimized when autostarted. ([#147](https://github.com/a-chacon/chaski-app/pull/147)) by @pguridi
- macOS-style app and menu bar icons. ([#146](https://github.com/a-chacon/chaski-app/pull/146)) by @pguridi
- Feed discovery looks for feeds in the links of the page, also tries `/feed.atom`, and runs up to three guesses at the same time. ([#171](https://github.com/a-chacon/chaski-app/pull/171)) by @pguridi

### Changed

- macOS bundle now requires macOS 13.3 and is ad-hoc signed. ([#142](https://github.com/a-chacon/chaski-app/pull/142), [#144](https://github.com/a-chacon/chaski-app/pull/144)) by @pguridi

### Fixed

- Hide keyboard settings on mobile. ([#135](https://github.com/a-chacon/chaski-app/pull/135)) by @a-chacon
- Missing action on the search new feeds button. ([#139](https://github.com/a-chacon/chaski-app/pull/139)) by @a-chacon
- Feed edit modal is saved on Enter. ([#140](https://github.com/a-chacon/chaski-app/pull/140)) by @a-chacon
- Settings show the current font and language. ([#165](https://github.com/a-chacon/chaski-app/pull/165)) by @pguridi
- Pages open at the top after a scrolled article. ([#169](https://github.com/a-chacon/chaski-app/pull/169)) by @pguridi
- Feeds keep refreshing when one can't be read. ([#181](https://github.com/a-chacon/chaski-app/pull/181)) by @pguridi
- All entries are saved when several feeds refresh at once ("database is locked"). ([#177](https://github.com/a-chacon/chaski-app/pull/177)) by @pguridi
- Selects keep a value when they need one. ([#163](https://github.com/a-chacon/chaski-app/pull/163)) by @pguridi
- Switches and icon buttons now have names for screen readers. ([#161](https://github.com/a-chacon/chaski-app/pull/161)) by @pguridi
- Feed discovery works for sites whose address ends in a slash. ([#171](https://github.com/a-chacon/chaski-app/pull/171)) by @pguridi
- Scroll position is kept when going back to a scrolled article. ([#187](https://github.com/a-chacon/chaski-app/pull/187)) by @pguridi
- The app doesn't take focus when started at login on macOS. ([#183](https://github.com/a-chacon/chaski-app/pull/183)) by @pguridi

## 0.10.0 - 2026-12-16

### Added

- Setting to let the user decide whether to use the discovery API.
- Auto refresh on startup.
- Setting to show/hide read entries in the entries list.
- Setting to choose between closing to tray or quitting.
- More serif fonts, with font preview in settings.
- Hook for swipe navigation (horizontal gestures).

### Changed

- URLs are sanitized and image resolving is improved.

### Fixed

- Removed animated ping because it caused high CPU consumption.
- Sidebar is updated when entries are marked as read.
- HTML is trimmed from title and description in Google Reader sync.

## 0.9.4 - 2026-11-27

### Fixed

- Auto select a feed in sidebar when visiting feed page.

### Added

- Font settings directly in the entry view. Also share actions where refactored.
- Content width customizable.

## 0.9.3 - 2026-11-25

### Chore

- Update Dependencies.

## 0.9.2 - 2026-11-24

### Fixed

- The final message now uses the screen height, so it is possible to mark the last entries as read.
- Last fetch and latest entry are now updated correctly.

### CI

- F-Droid reproducible build.

## 0.9.1 - 2026-11-21

### Added

- Mastodon links. You can follow Chaski at mastodon now! <https://mastodon.social/@chaskiapp>

### Fixed

- OPML import now supports both regular file paths and Android content paths.
- Cache is now dropped when switching accounts.

## 0.9.0 - 2026-11-06

### Added

- New feed and discover merged into a single page, with a preview page to see unfollowed sources.
- Fold/unfold all folders in the sidebar feed list.
- Indicator dot on folders that contain new entries.
- Keyboard navigation.
- Metadata to publish on F-Droid.

### Fixed

- Folders and feeds now use alphabetical order by default.

## 0.8.3 - 2026-10-24

### Added

- Export feeds to OPML from the new feed menu in the sidebar.

### Changed

- UI refactor: feed actions moved into a dedicated feed menu, and page actions for entry lists (index, feeds, folders, read later) are now normalized in a shared toolbar.

### Fixed

- Update feeds loop was not working; it now filters by account kind.
- Added database indexes to improve performance.

## 0.8.2 - 2026-10-18

### Added

- Entries are now inserted at the moment of importing an OPML, so imported feeds are populated immediately and folder refresh shows content.

### Fixed

- Hide the window on close so a second launch (single instance) can show it again.
- Catch errors in entries content to avoid failures when rendering malformed entries.

## 0.8.1 - 2026-10-16

### Added

- Pull down on the entry page to download the full content of the article.

### Changed

- Upgraded Tailwind CSS.

### Fixed

- Set external_id after adding a new feed in the app and syncing with Google Reader.
- Prevent duplicated entries being pulled on first page load.
- Fixes following the Tailwind CSS upgrade.

## 0.8.0 - 2026-10-12

### Added

- Android support. The app now runs on Android devices. This required a substantial UI refactor, so the app's appearance may change in this release.
- Internationalization (i18n) support. Spanish and English are supported.
- Home link in the window bar for quickly returning to the home view.
- Logs page to inspect application logs. This page helps diagnose problems in production.
- Improved Google Reader–compatible sync support; entries are now synced as well.

### Changed

- Mark entries as read on scroll instead of on hover (behavior change; may be a breaking UX change). Hover behavior does not work well on mobile, and marking on scroll is a more common pattern.

### Fixed

- Removed the account sync button from the accounts menu; Google Reader–style accounts now sync when entries are loaded.
- Scraping is now optional and must be triggered manually to be more respectful of publishers' pages.
- Removed duplicated titles from entry content.
- New accounts are set as the current account when created.
- "Read later" entries are always shown even if they were already marked as read.
- Links inside article views open in the external browser by default.
- Cache entries to preserve index/scroll position when returning to a list.
- Ensure the current account is correctly checked when loading local config and database data.
- Implement edit and sync for Google Reader–style accounts.

### CI

- Added Android build to CI pipelines.
