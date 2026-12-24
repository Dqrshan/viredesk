# viredesk.pages.dev

Static landing page in `public/`, plus one Pages Function (`functions/api/version.js`) that returns the latest release version, cached at the edge for ten minutes.

```sh
cd website
npx wrangler pages dev        # http://localhost:8788
npx wrangler pages deploy     # manual deploy; CI deploys on every push to main
```

Append `?scene=code|verify|allow|live` to pin one frame of the hero animation.

## Social preview image

`public/og.png` (1200 × 630) is rendered from `og/og.html`:

```sh
google-chrome --headless=new --hide-scrollbars --force-device-scale-factor=1 \
  --allow-file-access-from-files --window-size=1200,630 --virtual-time-budget=2000 \
  --screenshot=public/og.png "file://$PWD/og/og.html"
```

Search Console verification uses the `google-site-verification` meta tag in `public/index.html`. Submit `https://viredesk.pages.dev/sitemap.xml` after verifying.
