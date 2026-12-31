<div align="center">

# YouTube for Windows

**The real YouTube website in a compact Windows window.**

Rust &nbsp; / &nbsp; Tauri 2 &nbsp; / &nbsp; WebView2 &nbsp; / &nbsp; Windows x64

[Build](#build-from-source) &nbsp; · &nbsp; [Extensions](#extensions) &nbsp; · &nbsp; [Shortcuts](#keyboard-shortcuts) &nbsp; · &nbsp; [Storage](#your-data)

**[Download the latest Windows release](https://github.com/JustASocial/Youtube-Rust/releases/latest)**

</div>

---

The 25-pixel title bar holds navigation, window controls and the extensions you pin. The rest of the window belongs to [youtube.com](https://www.youtube.com/). YouTube handles playback, recommendations, sign-in and the language of the site.

The toolbar is painted with Win32 GDI. A separate local webview opens only when you need the menu or extension manager. The app requests Chromium's low-end device mode and switches WebView2 to a [lower memory target](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2_19) when inactive. Switching back restores the normal target. Actual memory use depends on the page, video quality, extensions and WebView2 runtime.

### Startup and caching

The window paints before the browser finishes starting. First launch and filter upgrades register the extensions before navigating to YouTube, avoiding a second page load. Later launches go straight to the site.

WebView2 reuses its HTTP disk cache and compiled JavaScript. The shell remembers up to eight public, versioned script and stylesheet paths from the home page for 12 hours and starts preloading them on the next visit. YouTube still controls cache freshness. The shell does not save copies of personalized HTML, account responses or videos for offline replay.

## Build from source

For a prebuilt copy, download the **Portable** or **Setup** EXE from [Releases](https://github.com/JustASocial/Youtube-Rust/releases). To compile both executables yourself, follow the steps below.

| Requirement | Used for |
| --- | --- |
| [Rust stable](https://rustup.rs/) with the Windows GNU x64 toolchain and [MinGW-w64](https://www.mingw-w64.org/) | Compiling both executables and Windows resources |
| [Python 3.10+](https://www.python.org/downloads/windows/) with Pillow and resvg-py | Preparing icons, language resources and extension packages |
| [PowerShell 7](https://github.com/PowerShell/PowerShell) | Running the release script |
| [WebView2 Evergreen Runtime](https://developer.microsoft.com/microsoft-edge/webview2/) | Running the app and installer |

Open PowerShell with MinGW-w64 on your PATH.

```powershell
git clone https://github.com/JustASocial/Youtube-Rust.git
Set-Location Youtube-Rust
rustup toolchain install stable-x86_64-pc-windows-gnu
rustup override set stable-x86_64-pc-windows-gnu
python -m pip install Pillow resvg-py
.\release.ps1
```

The first build downloads Cargo dependencies and five upstream packages. [prepare.py](prepare.py) checks their SHA-256 digests before use. If the Chrome Web Store has replaced a version, the build stops. Review the upstream changes before updating a pin. The filter generator also checks its uBO Lite input.

| Output | How to use it |
| --- | --- |
| `Release/Portable/YouTube.exe` | Run directly in a writable folder. |
| `Release/YouTubeSetup.exe` | Run to install or update for the current Windows user. |
| `Release/SHA256.txt` | Check the packaged files against the local build. |

Starting with 1.2.1, both executables bundle WebView2Loader.dll and unpack it to the local user cache on first launch. Windows still needs the WebView2 Runtime. The installer embeds the compiled app and verifies the files it writes.

## Extensions

Open the puzzle menu to enable, disable, pin or remove extensions. Reload YouTube after changing a content script.

| Included on first launch | Purpose |
| --- | --- |
| [SponsorBlock](https://chromewebstore.google.com/detail/mnjggcdmjocbbbhaepdhchncahnbgone) | Skip community-marked video segments |
| [Return YouTube Dislike](https://returnyoutubedislike.com/) | Show estimated dislike counts |
| [Picture-in-Picture by Google](https://chromewebstore.google.com/detail/hkgfoiooedgoejojocmhlaklaeopbecg) | Watch in a floating window |
| [Enhancer for YouTube](https://chromewebstore.google.com/detail/ponfpcnoihfmfllpaingbgckeeldkhle) | Add player controls. The app removes automatic setup tabs from its own unpacked copy. |
| [YouTube and Google ad filter](filter/) | Filter network requests, player responses, feed cards and Shorts |

The filter uses the network, site-specific cosmetic and scriptlet layers of [uBO Lite](https://github.com/uBlockOrigin/uBOL-home). The 1.1 build contains 14,587 block rules and 1,165 exceptions scoped to YouTube, embedded YouTube and Google. It bundles 34 relevant scriptlets across both execution worlds. A separate player observer clicks available skip buttons and temporarily speeds up identified ads without seeking the video.

This is an independent, pinned subset. It does not duplicate every feature or update channel of the official extension. Server-inserted ads may still play. See [filter provenance](filter/SOURCE.txt) and [the generator](filter/optimal.py). The source and GPL-3.0 license are packaged with the extension. Existing profiles upgrade the bundled filter automatically and retain its enabled or disabled state.

**From Chrome or Edge** · Select a profile and extension under **Chrome and Edge**. Import copies extension files into the app. Export saves them under `Downloads/YouTube Extensions`. Settings, cookies and passwords stay in the original browser.

**From the Chrome Web Store** · Paste a listing URL or extension ID under **Store**, review permissions, then install. The app verifies the CRX3 package and loads an unpacked copy into WebView2. Repeat the installation to update it. Browser-specific APIs and toolbar actions may be unavailable in WebView2.

## Keyboard shortcuts

| Action | Keys |
| --- | --- |
| App menu | <kbd>Alt</kbd> + <kbd>F</kbd> |
| Extensions | <kbd>Alt</kbd> + <kbd>E</kbd> |
| Picture-in-picture | <kbd>Alt</kbd> + <kbd>P</kbd> |
| Full screen | <kbd>F11</kbd> |
| Zoom in, out or reset | <kbd>Ctrl</kbd> + <kbd>+</kbd> / <kbd>−</kbd> / <kbd>0</kbd> |
| Print | <kbd>Ctrl</kbd> + <kbd>P</kbd> |

## Your data

The app stores its profile and settings in `Data` alongside the executable. Close the app before moving the folder. Uninstalling preserves the profile. Keep it private, as it can contain signed-in sessions.

The app and installer use Russian on Russian-language Windows and English everywhere else. Pass `--lang=ru` or `--lang=en` for one launch. Change the shell theme under **About this app**.

<details>
<summary><strong>Source map</strong></summary>

| Directory | Contents |
| --- | --- |
| [desktop](desktop/) | Native toolbar, WebView2 integration and extension management |
| [setup](setup/) | Tauri installer, shortcuts and uninstall registration |
| [ui](ui/) | Local HTML, CSS, JavaScript, Roboto Flex and Material Symbols |
| [filter](filter/) | Focused MV3 filter and rule generator |

The UI resources include the [Roboto Flex license](ui/OFL.txt) and the [Material icons license](ui/Apache.txt). Third-party extensions are downloaded at build time and remain subject to their own terms.

</details>

