# ADR 0004: Use PWA-Managed Cache Storage for Texture Delivery

## Status

Accepted

## Context

The game needs richer map and unit visuals without forcing players to redownload large texture files on every play session. Texture files may eventually be large enough that bundling all quality levels directly into the app shell would make first load and ordinary deploys too heavy.

The game is a browser-based Three.js app. Existing static assets live under `web/public/assets`, but there is no service worker or PWA installability layer yet. The texture feature needs low, medium, and high replacement quality tiers, automatic low-tier warmup, optional medium/high upgrades, and repeat-play caching.

Browser storage APIs have different tradeoffs:

- Cache Storage naturally stores URL-addressable HTTP responses and fits CDN/static asset delivery.
- IndexedDB can store blobs and metadata, but it is less natural as the primary store for large static files.
- Origin Private File System gives a more explicit app-owned file model, but it adds more implementation surface.
- Bundling texture packs with the app shell simplifies runtime lookup but makes first load and updates much heavier.
- A native launcher would provide stronger control over gigabytes of assets, but it changes the product shape.

Browser storage remains quota-managed and may be evicted unless persistence is granted. PWA installability and persistent storage requests improve the experience but do not guarantee permanent storage.

## Decision

Use a PWA-managed texture delivery system:

- Add PWA installability and service worker registration.
- Store texture file responses in Cache Storage.
- Store small metadata such as selected tier, manifest version, download state, and cache health in browser-local metadata such as IndexedDB or local settings.
- Drive validation and updates from a versioned Texture Manifest with per-file content hashes.
- Treat low, medium, and high as Replacement Texture Tiers that satisfy the same logical texture IDs at different resolutions.
- Request persistent storage at a user-appropriate moment, such as after install or when the user opts into medium/high.
- Keep graceful fallback behavior for quota failures, storage pressure, browser eviction, and unsupported APIs.

## Consequences

Positive consequences:

- Returning players can reuse large texture files instead of redownloading unchanged assets.
- The game can warm low-tier textures during menu/deck editor/setup screens.
- Medium/high quality can be recommended or user-selected without changing renderer lookup semantics.
- Per-file manifest hashes allow small updates without whole-tier invalidation.
- The app becomes installable and can support Cached Repeat Play.

Negative consequences:

- The app must own service worker lifecycle and cache versioning carefully.
- Browser storage is still quota-managed and cannot be treated as permanent disk ownership.
- Download planning, cache validation, and failure handling become product code.
- Tests need service worker/cache abstractions rather than direct hardcoded asset URLs.

## Alternatives Considered

### Bundle all textures with the app

Rejected because it makes first load and every deployment heavier, especially with multiple quality tiers.

### Store texture blobs primarily in IndexedDB

Rejected for primary file storage because the assets are URL-addressable static files. IndexedDB remains useful for small metadata.

### Use OPFS as the primary asset store

Deferred. OPFS could be useful if the project later needs explicit pack files, chunked binary archives, or launcher-like asset management, but it is more implementation surface than the first browser texture system needs.

### Native launcher

Rejected for this phase because the game is currently a browser app and the requested installability path is PWA.
