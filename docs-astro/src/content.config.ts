import { defineCollection } from 'astro:content';
import { docsLoader } from '@astrojs/starlight/loaders';
import { docsSchema } from '@astrojs/starlight/schema';
import { z } from 'astro/zod';

export const collections = {
	docs: defineCollection({
		// Content mirror is set up by scripts/setup-content.mjs (excludes archive, .well-known, SUMMARY.md)
		loader: docsLoader(),
		schema: docsSchema({
			extend: z.object({
				category: z.string().optional(),
				status: z.string().optional(),
				training_eligible: z.boolean().optional(),
				sort_order: z.number().optional(),
				training_rationale: z.string().optional(),
				schema_type: z.string().optional(),
				last_updated: z.string().optional(),
				mounted_from: z.string().optional(),
				capabilities: z.array(z.string()).optional(),
				code_anchors: z.array(z.string()).optional(),
				owner: z.string().optional(),
				review_cadence: z.string().optional(),
				topic: z.string().optional(),
				domain: z.string().optional(),
				authorship: z.string().optional(),
				authorship_model: z.string().optional(),
				origin: z.string().optional(),
				kb_tier: z.string().optional(),
				trust_tier: z.string().optional(),
				scope: z.string().optional(),
				review_by: z.string().optional(),
				verified_at: z.string().optional(),
				human_attested_by: z.string().optional(),
				supersedes: z.union([z.string(), z.array(z.string())]).optional(),
				superseded_by: z.string().optional(),
				sensitivity: z.string().optional(),
				sources: z.array(z.string()).optional(),
			})
		}),
	}),
};
