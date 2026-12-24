# viredesk.pages.dev

Static landing page in `public/`, plus one Pages Function (`functions/api/version.js`) that returns the latest release version, cached at the edge for ten minutes.

```sh
cd website
npx wrangler pages dev        # http://localhost:8788
npx wrangler pages deploy     # manual deploy; CI deploys on every push to main
```

Append `?scene=code|verify|allow|live` to pin one frame of the hero animation.
