<script lang="ts">
	import { path, t, type Lang } from '#lib/i18n';
	import { REPO } from '#lib/build';
	import BuildLink from './BuildLink.svelte';

	let { lang }: { lang: Lang } = $props();
</script>

<footer>
	<div class="wrap">
		<a href={path(lang, 'send')}>{t(lang, 'send')}</a>
		<a href={path(lang, 'recv')}>{t(lang, 'receive')}</a>
		<a href={`${REPO}/blob/main/docs/PROTOCOL.md`} rel="external">{t(lang, 'specLink')}</a>
		<a href={REPO} rel="external">{t(lang, 'ghLink')}</a>
		<a href={path(lang, 'privacy')}>{t(lang, 'privacyLink')}</a>
		<a href={path(lang, 'terms')}>{t(lang, 'termsLink')}</a>
		<span class="grow"></span>
		<BuildLink label={t(lang, 'buildLabel')} />
		<span>© 2026 MONDAY LABS LTD</span>
	</div>
</footer>
