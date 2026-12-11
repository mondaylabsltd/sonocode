<script lang="ts">
	// The privacy policy and the terms of service: one readable column, both languages.
	import { type Lang } from '#lib/i18n';
	import { LEGAL, UPDATED, inline } from '#lib/legal';
	import Seo from './Seo.svelte';
	import TopBar from './TopBar.svelte';
	import Footer from './Footer.svelte';

	let { lang, page }: { lang: Lang; page: 'privacy' | 'terms' } = $props();
	const L = $derived(LEGAL[lang]);
	const doc = $derived(L[page]);
</script>

<Seo {lang} {page} title={`${doc.title} — SonoCode`} description={doc.description} />

<div class="legal">
	<TopBar {lang} {page} />
	<main>
		<h1>{doc.title}</h1>
		<p class="tip">{L.updated}<time datetime={UPDATED}>{UPDATED}</time></p>
		{#if doc.summary}
			<h2>{L.summaryTitle}</h2>
			<ul>
				{#each doc.summary as item (item)}<li>{item}</li>{/each}
			</ul>
		{/if}
		{#each doc.sections as s, i (s.h)}
			<h2>{i + 1}. {s.h}</h2>
			{#each s.p ?? [] as para (para)}
				<p>
					{#each inline(para) as part, j (j)}{#if part.href}<a
								href={part.href}
								rel={part.href.startsWith('http') ? 'external' : undefined}>{part.text}</a
							>{:else if part.bold}<strong>{part.text}</strong>{:else}{part.text}{/if}{/each}
				</p>
			{/each}
			{#if s.list}
				<ul>
					{#each s.list as item (item)}<li>{item}</li>{/each}
				</ul>
			{/if}
		{/each}
	</main>
	<Footer {lang} />
</div>
