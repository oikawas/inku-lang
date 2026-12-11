## Download and install

The macOS app is published on GitHub Releases as a dmg file. The app is signed with a Developer ID and notarized by Apple.

### 1. Get the dmg

1. Open the [Releases](https://github.com/oikawas/inku-lang/releases) list.
2. Open the newest release whose name starts with `macos-v`.
3. Under Assets, download `Inku-macOS-<version>.dmg`.

> **Caution**
> The release marked "Latest" in the list is the Web release and has no dmg. Take it from a release whose name starts with `macos-v`.

### 2. Check the file (optional)

To check that the download is intact, download `SHA256SUMS` from the same release into the folder that holds the dmg. In that folder, type the following in Terminal.

```sh
shasum -a 256 --ignore-missing -c SHA256SUMS
```

`Inku-macOS-<version>.dmg: OK` means it matches. `--ignore-missing` skips the files you did not download.

### 3. Put it in Applications

1. Open the dmg.
2. Drag `Inku.app` to the {{ui:"Applications"}} folder.
3. Open Inku in {{ui:"Applications"}}. The first time, macOS asks whether to open an app downloaded from the internet. Press {{ui:"Open"}}.

The painting screen opens.

{{capture:home}}

### Open this help

You can also open this page from the app. Press {{ui:apple:railHelpLabel}} in the rail on the left, or open the {{ui:"Help"}} menu in the menu bar and choose {{ui:apple:railHelpLabel}} there. It opens in your default browser.

### Update

There is no automatic update. Get a new version from a release starting with `macos-v`, as in step 1. Quit Inku, and replace Inku in {{ui:"Applications"}} with `Inku.app` from the new dmg.

Your works and settings are in `~/Library/Application Support/app.inku.macos/`, and your API keys in the macOS keychain. Replacing the app does not remove them.

The full steps are in the Setup Guide's [Installing the macOS App](https://github.com/oikawas/inku-lang/blob/main/SETUP.md#installing-the-macos-app).
