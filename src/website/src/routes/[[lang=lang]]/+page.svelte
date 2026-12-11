<script lang="ts">
	import { path, t as tr, type Key } from '#lib/i18n';
	import { onDestroy } from 'svelte';
	import { SPEEDS, SPEED_LIST, SAMPLE_RATE } from '#lib/protocol';
	import { SendSound } from '#lib/send/sound';
	import { fmtBytes } from '#lib/format';
	import { REPO, specUrl } from '#lib/build';
	import Seo from '#lib/ui/Seo.svelte';
	import TopBar from '#lib/ui/TopBar.svelte';
	import Footer from '#lib/ui/Footer.svelte';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();
	const lang = $derived(data.lang);
	const t = (key: Key) => tr(lang, key);

	const speedRows = SPEED_LIST.map((s) => ({
		key: s,
		label: `speed${s[0].toUpperCase()}${s.slice(1)}` as Key,
		use: `use${s[0].toUpperCase()}${s.slice(1)}` as Key,
		rate: SPEEDS[s].rate
	}));
	// bar heights of the hero picture (a still spectrum, animated by CSS)
	const bars = Array.from({ length: 28 }, (_, i) => {
		const x = i / 27;
		const h = 0.35 + 0.65 * Math.sin(Math.PI * x) * (0.75 + 0.25 * Math.sin(i * 1.7));
		return { h: Math.round(h * 150), d: ((i * 0.137) % 1.6).toFixed(2) };
	});
	// A sample: a short text as real SonoCode sound (a ggwave message at Fast), made here and
	// played twice.
	let sample: AudioContext | null = $state(null);
	async function listen() {
		if (sample) return stopSample();
		const C =
			window.AudioContext ||
			(window as unknown as { webkitAudioContext: typeof AudioContext }).webkitAudioContext;
		const nav = navigator as unknown as { audioSession?: { type: string } };
		if (nav.audioSession) nav.audioSession.type = 'playback';
		const ctx = new C({ sampleRate: SAMPLE_RATE });
		sample = ctx;
		const data = new TextEncoder().encode('Hello from SonoCode! https://sonocode.link');
		const sound = new SendSound();
		await sound.start('message.txt', data, true, 'fast');
		const parts = [await sound.next(), await sound.next()];
		sound.destroy();
		const buf = ctx.createBuffer(
			1,
			parts.reduce((a, p) => a + p.length, 0),
			SAMPLE_RATE
		);
		const ch = buf.getChannelData(0);
		let at = 0;
		for (const p of parts) {
			ch.set(p, at);
			at += p.length;
		}
		const src = ctx.createBufferSource();
		const gain = ctx.createGain();
		src.buffer = buf;
		src.connect(gain).connect(ctx.destination);
		const t0 = ctx.currentTime + 0.05;
		gain.gain.setValueAtTime(0, t0);
		gain.gain.linearRampToValueAtTime(0.8, t0 + 0.1);
		gain.gain.setValueAtTime(0.8, t0 + buf.duration - 0.3);
		gain.gain.linearRampToValueAtTime(0, t0 + buf.duration);
		src.onended = stopSample;
		src.start(t0);
	}
	function stopSample() {
		sample?.close().catch(() => {});
		sample = null;
	}
	onDestroy(stopSample);

	const jsonLd = $derived({
		'@context': 'https://schema.org',
		'@type': 'WebApplication',
		name: 'SonoCode',
		url: `${__SITE__}${path(lang, '')}`,
		applicationCategory: 'UtilitiesApplication',
		operatingSystem: 'Any (web browser)',
		offers: { '@type': 'Offer', price: '0', priceCurrency: 'USD' },
		description: t('descHome')
	});
</script>

<Seo {lang} page="" title={t('titleHome')} description={t('descHome')} {jsonLd} />

<TopBar {lang} page="" />

<main>
	<div class="wrap hero">
		<div>
			<h1>
				{#if lang === 'zh'}用<em>声音</em>传文件。{:else}Send files with <em>sound</em>.{/if}
			</h1>
			<p>{t('heroSub')}</p>
			<div class="row">
				<a class="btn primary big" href={path(lang, 'send')}>{t('goSend')}</a>
				<a class="btn big" href={path(lang, 'recv')}>{t('goRecv')}</a>
				<button type="button" class="btn ghost big" onclick={listen} data-listen
					>{sample ? `■ ${t('stopListen')}` : `▶ ${t('listen')}`}</button
				>
			</div>
			<p class="note">{t('heroNote')}</p>
		</div>
		<div class="wave" aria-hidden="true">
			{#each bars as b, i (i)}<i style={`height:${b.h}px;animation-delay:-${b.d}s`}></i>{/each}
		</div>
	</div>

	<section>
		<div class="wrap">
			<h2>{t('howTitle')}</h2>
			<div class="cards">
				<div class="card">
					<span class="n">1</span>
					<h3>{t('how1T')}</h3>
					<p>{t('how1D')}</p>
				</div>
				<div class="card">
					<span class="n">2</span>
					<h3>{t('how2T')}</h3>
					<p>{t('how2D')}</p>
				</div>
				<div class="card">
					<span class="n">3</span>
					<h3>{t('how3T')}</h3>
					<p>{t('how3D')}</p>
				</div>
			</div>
		</div>
	</section>

	<section>
		<div class="wrap">
			<h2>{t('whyTitle')}</h2>
			<div class="cards">
				<div class="card">
					<h3>{t('why1T')}</h3>
					<p>{t('why1D')}</p>
				</div>
				<div class="card">
					<h3>{t('why2T')}</h3>
					<p>{t('why2D')}</p>
				</div>
				<div class="card">
					<h3>{t('why3T')}</h3>
					<p>{t('why3D')}</p>
				</div>
				<div class="card">
					<h3>{t('why4T')}</h3>
					<p>{t('why4D')}</p>
				</div>
			</div>
		</div>
	</section>

	<section>
		<div class="wrap">
			<h2>{t('speedsTitle')}</h2>
			<p class="lead">{t('speedsDesc')}</p>
			<table class="speeds-table">
				<thead>
					<tr><th>{t('tableSpeed')}</th><th>{t('tableRate')}</th><th>{t('tableUse')}</th></tr>
				</thead>
				<tbody>
					{#each speedRows as r (r.key)}
						<tr>
							<td><b>{t(r.label)}</b></td>
							<td class="num">{fmtBytes(r.rate)}/s</td>
							<td>{t(r.use)}</td>
						</tr>
					{/each}
				</tbody>
			</table>
		</div>
	</section>

	<section>
		<div class="wrap">
			<h2>{t('openTitle')}</h2>
			<p class="lead">{t('openDesc')}</p>
			<div class="row">
				<a class="btn" href={specUrl(lang)} rel="external">{t('specLink')}</a>
				<a class="btn ghost" href={REPO} rel="external">{t('ghLink')}</a>
			</div>
		</div>
	</section>

	<section>
		<div class="wrap">
			<h2>{t('faqTitle')}</h2>
			<details>
				<summary>{t('faq1Q')}</summary>
				<p>{t('faq1A')}</p>
			</details>
			<details>
				<summary>{t('faq2Q')}</summary>
				<p>{t('faq2A')}</p>
			</details>
			<details>
				<summary>{t('faq3Q')}</summary>
				<p>{t('faq3A')}</p>
			</details>
			<details>
				<summary>{t('faq4Q')}</summary>
				<p>{t('faq4A')}</p>
			</details>
		</div>
	</section>
</main>

<Footer {lang} />
