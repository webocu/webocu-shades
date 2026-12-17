# Install

| | |
|---|---|
| App id | `webocu.shades` |
| Package | ipk, `type: native`; the app runs in the Developer Mode jail |
| Root | optional: the TV's energy saving where the TV refuses the app, and Start with TV, through the Homebrew Channel (`luna://org.webosbrew.hbchannel.service/exec`) |
| Licence | MIT; SDL-webOS (zlib) is bundled, see [THIRD_PARTY_NOTICES.md](../THIRD_PARTY_NOTICES.md) |

## From the Homebrew Channel (rooted TV)

1. Open the Homebrew Channel, then **Settings → Add repository**.
2. Enter `https://webocu.github.io/`
3. Open **WebOCU Shades** in the list and press **Install**.

The repository is the catalog of the WebOCU apps
([webocu/webocu.github.io](https://github.com/webocu/webocu.github.io)); the package itself is the
`.ipk` of the release, and the TV checks its hash.

## With the webOS CLI (Developer Mode or root)

Download `webocu.shades_<version>_arm.ipk` from
[Releases](https://github.com/webocu/webocu-shades/releases), then:

```sh
ares-install --device tv webocu.shades_<version>_arm.ipk
ares-launch  --device tv webocu.shades
```

On a rooted TV `make tv-install` installs it over ssh, once `make tv-add TV=<ip>` has bound the TV
(see [On the TV](tv.md)).
