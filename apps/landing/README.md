# Keepr landing page

Use Node.js 22 and run these commands from the repository root.

```sh
npm --prefix apps/landing ci
npm --prefix apps/landing run dev
```

The landing page runs at http://localhost:3000. Run `npm --prefix apps/landing run typecheck` to check TypeScript.

## Build with local documentation and Windows downloads

On Windows with the Tauri build prerequisites installed, generate the NSIS installer, documentation, Markdown guide, and checksums before exporting the website.

```sh
npm --prefix apps/desktop ci
npm --prefix apps/desktop run tauri -- build --bundles nsis
npm --prefix apps/docs ci
npm --prefix apps/landing run prepare:downloads
npm --prefix apps/landing run build
```

Serve `apps/landing/.next-build/` as a static site with directory indexes enabled. The docs and download links require the generated files. The source lives in the repository, while `public/docs/`, `public/downloads/`, and the static export stay local. Check the installer signature and checksums before a public release.
