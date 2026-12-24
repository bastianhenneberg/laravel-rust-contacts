import { usePage } from '@inertiajs/react';
import { describe, expect, it, vi } from 'vite-plus/test';

import { messages, useTranslation } from '../vendor/contacts/i18n';
import { toasts } from '../vendor/contacts/toasts';
import serverGerman from '../../../lang/de.json';

function translate(locale: string | undefined, translations?: object) {
    vi.mocked(usePage).mockReturnValue({ props: { locale, translations } } as unknown as ReturnType<typeof usePage>);
    return useTranslation().t;
}

describe('useTranslation', () => {
    it('reads the language of a locale with a region, either way it is written', () => {
        expect(translate('de_DE')('contacts.kinds.org')).toBe('Unternehmen');
        expect(translate('de-AT')('contacts.kinds.org')).toBe('Unternehmen');
        expect(translate('en-GB')('contacts.kinds.org')).toBe('Organization');
    });

    it('falls back to English for a language it lacks, even one named like a property of every object', () => {
        for (const locale of [undefined, 'fr', 'constructor', '__proto__', 'toString', 'hasOwnProperty']) {
            expect(translate(locale)('contacts.kinds.individual')).toBe('Person');
        }
    });

    it.each([
        ['by its whole key', { 'contacts.kinds.org': 'Firma' }],
        ['in groups', { contacts: { kinds: { org: 'Firma' } } }],
    ])('takes the application’s wording, shared %s, over its own', (_, translations) => {
        const t = translate('de', translations);

        expect(t('contacts.kinds.org')).toBe('Firma');
        expect(t('contacts.kinds.individual')).toBe('Person');
    });

    it('replaces each placeholder by its whole name, and leaves one it isn’t given', () => {
        const t = translate('en');

        expect(t('contacts.show.more_people', { shown: 50, count: 120 })).toBe('The first 50 of 120 people.');
        expect(t('contacts.show.more_people', { count: 120 })).toBe('The first :shown of 120 people.');
        expect(t('contacts.show.more_people', { shown: 1, count: 2, constructor: 'x' })).toBe(
            'The first 1 of 2 people.',
        );
    });

    it('never addresses the reader as “Sie” in German', () => {
        const german = [...Object.entries(messages.de), ...Object.entries(toasts.de), ...Object.entries(serverGerman)];
        // “Sie” before a verb of one person is a thing, such as a contact, not the reader.
        const formal = /\bSie\b(?! (?:wird|geht|ist|hat)\b)|\b(?:Ihnen|Ihre?[mnrs]?)\b/;

        expect(german.length).toBeGreaterThan(100);
        for (const [key, text] of german) {
            expect(text, key).not.toMatch(formal);
        }
    });

    it('has every text in German and English, and no empty one', () => {
        expect(Object.keys(messages.de).sort()).toEqual(Object.keys(messages.en).sort());
        for (const locale of ['de', 'en']) {
            for (const [key, text] of Object.entries(messages[locale])) {
                expect(text.trim(), `${locale}: ${key}`).not.toBe('');
            }
        }
    });
});
