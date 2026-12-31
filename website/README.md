# viredesk.pages.dev

Static landing page in `public/`, plus two Pages Functions: `functions/api/version.js` returns the latest release version (cached for ten minutes) and `functions/api/stats.js` returns the GitHub numbers.

```sh
cd website
npx wrangler pages dev        # http://localhost:8788
npx wrangler pages deploy     # manual deploy; CI deploys on every push to main
```

Append `?scene=code|verify|allow|live` to pin one frame of the hero animation.

## GitHub numbers

The "Built in the open" section reads `/api/stats` (`functions/api/stats.js`), cached for an hour. Downloads, stars and forks come straight from GitHub. Views and clones are live only when the Pages secret `GITHUB_TOKEN` is set, using a fine-grained token limited to this repository with read-only "Administration" permission:

```sh
npx wrangler pages secret put GITHUB_TOKEN --project-name viredesk
```

Then redeploy. GitHub keeps only 14 days of traffic, so the function saves every day it sees in the `STATS` KV namespace (bound in `wrangler.jsonc`). It writes only when someone requests `/api/stats`, so `.github/workflows/stats.yml` requests it once a day. `public/stats.json` is the fallback when GitHub or KV does not answer, and `node scripts/stats.mjs` refreshes it (needs `gh` with push access).

## Social preview image

`public/og.png` (1200 × 630) is rendered from `og/og.html`:

```sh
google-chrome --headless=new --hide-scrollbars --force-device-scale-factor=1 \
  --allow-file-access-from-files --window-size=1200,630 --virtual-time-budget=2000 \
  --screenshot=public/og.png "file://$PWD/og/og.html"
```

Search Console verification uses the `google-site-verification` meta tag in `public/index.html`. Submit `https://viredesk.pages.dev/sitemap.xml` after verifying.

## README banner

`docs/banner.webp` (1600 × 533) is rendered from `og/banner.html`:

```sh
google-chrome --headless=new --hide-scrollbars --force-device-scale-factor=1 \
  --allow-file-access-from-files --window-size=1600,533 --virtual-time-budget=3000 \
  --screenshot=/tmp/banner.png "file://$PWD/og/banner.html"
magick /tmp/banner.png -quality 92 ../docs/banner.webp
```
