# Keepr Documentation (`apps/docs`)

Static documentation website for Keepr built with [Astro](https://astro.build) and [Starlight](https://starlight.astro.build).

## Local Development

```powershell
cd apps/docs
npm install
npm run dev
```

Preview production output locally:

```powershell
npm run build
npm run preview
```

## Deploying on Vercel

1. Import the `Keepr` repository in Vercel.
2. Set **Root Directory** to `apps/docs`.
3. Keep the detected **Astro** preset (`npm run build`, output directory `dist`).
4. Uses Node.js `22.x` automatically via `package.json` `engines`.
