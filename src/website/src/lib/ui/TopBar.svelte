<script lang="ts">
	// The bar at the top of every page: the brand, Send and Receive, and the other language.
	import { goto } from '$app/navigation';
	import { path, t, type Lang, type Page } from '#lib/i18n';
	import Mark from './Mark.svelte';

	let { lang, page }: { lang: Lang; page: Page } = $props();
	const other = $derived<Lang>(lang === 'zh' ? 'en' : 'zh');

	function switchLang() {
		try {
			localStorage.setItem('sono.lang', other);
		} catch {
			/* private mode */
		}
		goto(path(other, page) + location.search);
	}
</script>

<header class="top">
	<div class="wrap">
		<a class="brand" href={path(lang, '')}><Mark /><span>SonoCode</span></a>
		<nav class="nav" aria-label="SonoCode">
			<a href={path(lang, 'send')} aria-current={page === 'send' ? 'page' : undefined}
				>{t(lang, 'send')}</a
			>
			<a href={path(lang, 'recv')} aria-current={page === 'recv' ? 'page' : undefined}
				>{t(lang, 'receive')}</a
			>
			<button
				type="button"
				onclick={switchLang}
				title={t(lang, 'langTitle')}
				lang={other === 'zh' ? 'zh-CN' : 'en'}>{t(lang, 'langName')}</button
			>
		</nav>
	</div>
</header>
