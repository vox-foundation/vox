import { getCollection } from 'astro:content';
import { previewIndex } from '../utils/link-previews.mjs';

// Fetched lazily by LinkPreviews.astro on the first hover/focus of an internal link.
export async function GET() {
  return new Response(JSON.stringify(previewIndex(await getCollection('docs'))), {
    headers: { 'Content-Type': 'application/json' },
  });
}
