import assert from 'node:assert/strict';
import { test } from 'node:test';
import { parseSiteHref, sanskritOf, sanskritWords, siteHref } from './site-links';

const ORIGIN = 'https://tools.example.org';
const parse = (href: string) => parseSiteHref(href, ORIGIN);

test('dictionary, sūtra, dhātu and table pages', () => {
  assert.deepEqual(parse('/entry/123'), { kind: 'entry', id: 123 });
  assert.deepEqual(parse(`${ORIGIN}/entry/9/`), { kind: 'entry', id: 9 });
  assert.deepEqual(parse('/sutra/1.1.001'), { kind: 'sutra', id: '1.1.001' });
  assert.deepEqual(parse('/dhatu/7'), { kind: 'dhatu', id: 7 });
  assert.deepEqual(parse('/paradigm/45'), { kind: 'paradigm', id: 45 });
  assert.deepEqual(parse('/paradigm/45?cell=3'), { kind: 'paradigm', id: 45, cell: 3 });
});

test('vidyut tools', () => {
  assert.deepEqual(parse('/vidyut/nama?stem=राम&linga=stri'), {
    kind: 'nama',
    stem: 'राम',
    linga: 'stri'
  });
  assert.deepEqual(parse('/vidyut/nama?stem=%E0%A4%B0%E0%A4%BE%E0%A4%AE'), {
    kind: 'nama',
    stem: 'राम'
  });
  assert.deepEqual(parse('/vidyut/dhatu?code=01.0001&sanadi=nic,san&upa=प्र&prayoga=karmani'), {
    kind: 'conjugation',
    dhatu: { code: '01.0001', sanadi: ['nic', 'san'], upasargas: ['प्र'] },
    prayoga: 'karmani'
  });
  assert.deepEqual(parse('/vidyut/dhatu?code=01.0001&tab=krt'), {
    kind: 'conjugation',
    dhatu: { code: '01.0001' },
    krt: true
  });
  // The verse keeps its lines.
  assert.deepEqual(parse('/vidyut/cheda?q=धर्मक्षेत्रे कुरुक्षेत्रे।\nमामकाः पाण्डवाः॥'), {
    kind: 'cheda',
    text: 'धर्मक्षेत्रे कुरुक्षेत्रे।\nमामकाः पाण्डवाः॥'
  });
});

test('other pages and the web', () => {
  assert.deepEqual(parse('/vidyut/chandas'), { kind: 'page', href: '/vidyut/chandas' });
  assert.deepEqual(parse('/dict/mw'), { kind: 'page', href: '/dict/mw' });
  assert.deepEqual(parse('/entry/abc'), { kind: 'page', href: '/entry/abc' });
  // Its text survives an `href`.
  assert.deepEqual(parse('/vidyut/chandas?v=धर्मक्षेत्रे।\nमामकाः॥'), {
    kind: 'page',
    href: `/vidyut/chandas?v=${encodeURIComponent('धर्मक्षेत्रे।\nमामकाः॥')}`
  });
  assert.equal(parse('https://example.com/entry/1'), null);
  assert.equal(parse('//example.com/x'), null);
  assert.equal(parse('mailto:someone@example.com'), null);
});

test('addresses round-trip', () => {
  const targets = [
    '/entry/1',
    '/sutra/6.1.077',
    '/paradigm/4?cell=0',
    '/vidyut/nama?stem=राम&linga=napumsaka',
    '/vidyut/dhatu?code=02.0001&sanadi=nic&upa=प्र,सम्&prayoga=bhave&tab=krt',
    '/vidyut/cheda?q=रामो राजमणिः।\nसदा विजयते॥'
  ];
  for (const href of targets) {
    const target = parse(href)!;
    assert.deepEqual(parse(siteHref(target)), target, href);
  }
});

test('the Sanskrit of a message', () => {
  assert.equal(
    sanskritOf('Replace पद्माक्ष in गोविन्द पद्माक्ष नमो नमस्ते (Indravajrā) with another'),
    'गोविन्द पद्माक्ष नमो नमस्ते'
  );
  assert.equal(
    sanskritOf('Polish this:\nधर्मक्षेत्रे कुरुक्षेत्रे समवेता युयुत्सवः ।\nमामकाः पाण्डवाश्चैव किमकुर्वत सञ्जय ॥'),
    'धर्मक्षेत्रे कुरुक्षेत्रे समवेता युयुत्सवः ।\nमामकाः पाण्डवाश्चैव किमकुर्वत सञ्जय ॥'
  );
  assert.equal(sanskritOf('A word for Vishnu, pattern _ _ . _ _ .'), '');
  assert.equal(sanskritWords('“रामः” and सीता'), 2);
});
