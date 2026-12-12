# Specification — Client Profile

**Status:** Draft requirements; current persistence implementation is partial.

## Purpose

Maintain a durable client profile that can be restored on another app launch and used by later grooming discovery experiences.

## Current implementation observations

- Email verification recovery initializes the client profile through the transactional outbox worker.
- Client profile behavior is represented by a domain aggregate, versioned events, and the shared JSONB user-view projection.
- Authenticated `GET /api/v1/me/profile` returns initialization state, avatar source URL/crop coordinates, and semantic style tags.
- The client profile store requests this view after session restoration, login, and email verification.
- The onboarding store keeps the original Cloudinary asset URL separate from the crop-transformed display URL. This allows persisted crop metadata to be rendered consistently and re-cropping to use the original source image.
- Updating an existing crop sends the original asset URL and new crop coordinates through the existing avatar update endpoint; it does not upload the same source image again.
- The onboarding interface remains intentionally small: the user can replace the current photo or remove it. A separate photo-library/gallery screen is deferred to later profile work.
- Every new upload receives a fresh `asset_id` and Cloudinary asset URL. Re-uploading identical image bytes creates another saved photo instance; there is no content-level deduplication. The ID is created once for the logical upload and reused across metadata-save retries.
- The `avatar_assets` table is the saved-photo library: one row per uploaded asset, including owner, original URL, crop metadata, lifecycle status, and selection state. The aggregate and profile projection expose the one currently selected asset.
- `AvatarUpdated` adds/selects an asset and updates its crop metadata. Replacing a photo deselects the prior asset but keeps it in `available` state; replacement never creates a deletion job. Re-cropping reuses the same asset ID and URL without re-uploading.
- Explicit removal is represented by `ClientProfileCommand::RemoveAvatar` and `ClientProfileEvent::AvatarRemoved`, exposed through authenticated `DELETE /api/v1/client/avatar`. It targets the selected asset ID, clears the selected profile reference, and permanently schedules that exact saved asset for remote deletion. Repeating removal is a no-op.
- Only `AvatarRemoved` inserts an `avatar_asset_cleanup_outbox` row, in the same PostgreSQL transaction as the event and asset-state transition. Replacement and crop-only updates do not enqueue cleanup.
- A backend worker claims cleanup jobs with `FOR UPDATE SKIP LOCKED`, locks and verifies that the referenced saved asset is `deletion_pending` and not selected, then calls Cloudinary's signed Upload API destroy endpoint with CDN invalidation enabled. Provider failures are retained with exponential retries; expired leases are reclaimable after process restart.
- The worker re-validates the owner-scoped original URL before deriving the Cloudinary public ID. It does not accept a public ID or deletion URL from the client. A PostgreSQL advisory lock serializes avatar mutations with permanent deletion.
- Upload, metadata-save, crop-save, and profile-removal failures retain a retryable operation in the client composable. A metadata save retry reuses the Cloudinary URL already received instead of uploading the asset again.
- Skipping the avatar onboarding step discards unsaved local edits but does not clear an already-persisted avatar from the client profile store.

## V1 expectations

- Retrieve the authenticated client's own persisted profile.
- Derive ownership from authenticated server context.
- Return only profile fields already persisted and approved for client exposure.
- Restore profile state after session refresh.
- Distinguish a missing profile from a transport/server failure.
- Preserve unsaved local onboarding drafts during profile hydration.
- Keep profile commands and events within the existing CQRS/domain flow.

## Fields

Do not assume the registration fields are the complete profile schema. Inspect current DTOs, aggregates, events, projection, and migrations before defining the read response.

The current signup API accepts full name, date of birth, and gender; those identity fields are not added to this client-profile response. The response is limited to fields from the client-profile projection.

The selected avatar projection contains the saved asset ID, source URL, and crop coordinates. The relational `avatar_assets` library retains all uploaded photos and their selection/deletion state; the profile read endpoint currently returns only the selected photo. The projection also stores `selected_styles` as semantic tags after resolving the submitted photo IDs. The mapping is many-to-many, so the original selected photo IDs cannot be reconstructed reliably. The client keeps returned tags separate from its local selected-card IDs; no reverse mapping is guessed.

The projection also contains city, search radius, and onboarding-completion fields, but current code initializes them to defaults and has no corresponding update events. They are not treated as user-entered persisted settings in this read contract.

## Remaining lifecycle decisions and limits

- Cloudinary backups, when enabled for the product environment, may retain deleted assets in backup storage. CDN invalidation is requested, but cached copies can take a few seconds to several minutes to expire. Product/account-retention policy should account for those provider-level behaviors.
- Permanent photo deletion is asynchronous and eventually consistent: the selected profile reference is cleared in the event transaction, the saved asset is marked `deletion_pending`, and Cloudinary deletion is retried by the backend until the provider confirms deletion. Replacing a photo never triggers this path.
- Define the operational alerting/administration policy for jobs that keep failing after repeated provider or configuration errors. Jobs currently retry indefinitely with bounded backoff and expose attempt count and last error in PostgreSQL.
- Profile visibility and privacy rules.
- Account deletion and data-retention behavior.
- Whether profile completeness gates onboarding completion.
