import { api } from './http';
import type { ApiResponse } from './envelopes';
import type { StyleCollectionResponse, StylePhotoResponse } from './style-catalog.contracts';

export const styleCatalogApi = {
  async getCollections(): Promise<ApiResponse<StyleCollectionResponse[]>> {
    return api.get<StyleCollectionResponse[]>('/style-photos/collections');
  },

  async getPhotos(collectionKey: string): Promise<ApiResponse<StylePhotoResponse[]>> {
    const query = encodeURIComponent(collectionKey);
    return api.get<StylePhotoResponse[]>(`/style-photos?category=${query}`);
  },
};
