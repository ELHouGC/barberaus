export type LocalizedText = Record<string, string>;

export interface StyleCollectionResponse {
  collection_key: string;
  display_name: LocalizedText;
}

export interface StylePhotoResponse {
  photo_id: string;
  image_url: string;
  alt_text: LocalizedText;
  tag_keys: string[];
}
