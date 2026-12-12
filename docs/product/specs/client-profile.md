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
- Avatar removal is represented by `ClientProfileCommand::RemoveAvatar` and `ClientProfileEvent::AvatarRemoved`, exposed through authenticated `DELETE /api/v1/client/avatar`. The event clears the avatar from the projection and aggregate; repeating removal is a no-op.
- The PostgreSQL `events` insert trigger creates an `avatar_asset_cleanup_outbox` row in the same transaction as `AvatarRemoved`; the HTTP request does not call Cloudinary directly.
- Replacing an existing avatar also records `previous_avatar_url` on the new `AvatarUpdated` event. The same PostgreSQL trigger queues the detached source asset in that event transaction; initial uploads and crop-only updates do not enqueue cleanup.
- A backend worker claims cleanup jobs with `FOR UPDATE SKIP LOCKED`, verifies the latest avatar event, and calls Cloudinary's signed Upload API destroy endpoint with CDN invalidation enabled. Provider failures are retained with exponential retries; expired leases are reclaimable after process restart.
- The worker uses an owner-scoped, validated original asset URL to derive the Cloudinary public ID. It does not accept a public ID or delete URL supplied separately by the client.
- A PostgreSQL advisory lock serializes avatar update/removal event inserts with the worker's final reference check and remote deletion. If the same asset has been reattached before cleanup starts, the job is marked skipped instead of deleting the active image.
- Once a cleanup job exists, the backend rejects attempts to attach that exact Cloudinary URL again with `AVATAR_ASSET_PENDING_DELETION`; the client is told to upload the source again, which creates a new asset. The database trigger repeats this check under the same advisory lock to close the race between the application check and event append.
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

The avatar URL and crop coordinates are persisted together. The projection stores `selected_styles` as semantic tags after resolving the submitted photo IDs. The mapping is many-to-many, so the original selected photo IDs cannot be reconstructed reliably. The client keeps returned tags separate from its local selected-card IDs; no reverse mapping is guessed.

The projection also contains city, search radius, and onboarding-completion fields, but current code initializes them to defaults and has no corresponding update events. They are not treated as user-entered persisted settings in this read contract.

## Remaining lifecycle decisions and limits

- Cloudinary backups, when enabled for the product environment, may retain deleted assets in backup storage. CDN invalidation is requested, but cached copies can take a few seconds to several minutes to expire. Product/account-retention policy should account for those provider-level behaviors.
- Cleanup is asynchronous and eventually consistent: the profile reference is removed when the API succeeds; Cloudinary deletion is retried in the backend until it succeeds or the same asset is detected as active again.
- Define the operational alerting/administration policy for jobs that keep failing after repeated provider or configuration errors. Jobs currently retry indefinitely with bounded backoff and expose attempt count and last error in PostgreSQL.
- Profile visibility and privacy rules.
- Account deletion and data-retention behavior.
- Whether profile completeness gates onboarding completion.
