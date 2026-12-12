import type { CropCoordinates } from '@/transport/profile.contracts'

/**
 * Builds a Cloudinary delivery URL for the persisted crop.
 *
 * The API stores the original, owner-scoped upload URL and crop rectangle.
 * Keeping the original URL in profile state allows the user to re-crop the
 * source image later; only display URLs receive this transformation.
 */
export function cloudinaryAvatarDisplayUrl(
  assetUrl: string,
  crop: CropCoordinates | null,
): string {
  if (!crop || crop.width <= 0 || crop.height <= 0) return assetUrl

  try {
    const url = new URL(assetUrl)
    const segments = url.pathname.split('/')
    const uploadIndex = segments.indexOf('upload')

    if (uploadIndex === -1) return assetUrl

    const transformation =
      `c_crop,x_${crop.x},y_${crop.y},w_${crop.width},h_${crop.height}`

    segments.splice(uploadIndex + 1, 0, transformation)
    url.pathname = segments.join('/')

    return url.toString()
  } catch {
    // A malformed or non-Cloudinary URL should not make profile restoration fail.
    return assetUrl
  }
}
