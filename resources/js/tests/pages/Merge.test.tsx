import { router } from '@inertiajs/react';
import { render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vite-plus/test';

import { type ContactsMergeSide } from '@/wayfinder/pages';

import Merge from '../../pages/vendor/contacts/Merge';
import { ada, inLocale, words } from '../ui';

const merge = vi.spyOn(router, 'post');
const scrolled = vi.fn();
Element.prototype.scrollIntoView = scrolled;

const stays: ContactsMergeSide = { ...ada, id: 7, display_name: 'Ada Lovelace', version: 3, href: '/crm/contacts/7' };
const goes: ContactsMergeSide = {
    ...ada,
    id: 8,
    display_name: 'A. Lovelace',
    version: 5,
    href: '/crm/contacts/8',
    given_name: 'A.',
    emails: [{ address: 'a.lovelace@example.org', kind: 'home' }],
    phones: [],
    addresses: [],
    note: null,
};

describe.each(['de', 'en'])('Merge (%s)', (locale) => {
    const t = words(locale);

    beforeEach(() => merge.mockClear());

    function show(chosen: boolean, errors: Record<string, string> = {}) {
        inLocale(locale, '/crm/contacts/7/merges/create?search=lovelace', errors);
        render(
            <Merge
                contact={stays}
                search="lovelace"
                candidates={[
                    {
                        id: 8,
                        kind: 'individual',
                        display_name: 'A. Lovelace',
                        email: 'a.lovelace@example.org',
                        phone: null,
                        organizations: [],
                        links: [],
                        choose: '/crm/contacts/7/merges/create?search=lovelace&from=8',
                    },
                ]}
                from={chosen ? goes : null}
                preview={
                    chosen
                        ? {
                              display_name: 'Ada Lovelace',
                              birthday: ada.birthday,
                              job_title: ada.job_title,
                              note: 'Met at the conference.',
                              emails: [...ada.emails, ...goes.emails],
                              phones: ada.phones,
                              urls: ada.urls,
                              addresses: ada.addresses,
                          }
                        : null
                }
                swap={chosen ? '/crm/contacts/8/merges/create?from=7' : null}
                action="/crm/contacts/7/merges"
                back="/crm/contacts/7"
            />,
        );
    }

    it('finds the other contact and offers to choose it', () => {
        show(false);

        expect(
            screen.getByRole('heading', { level: 1, name: t('contacts.merge.title', { name: 'Ada Lovelace' }) }),
        ).toBeTruthy();
        expect((screen.getByLabelText(t('contacts.merge.search')) as HTMLInputElement).value).toBe('lovelace');
        const found = screen.getByRole('list', { name: t('contacts.merge.found') });
        expect(
            within(found)
                .getByRole('link', { name: t('contacts.merge.choose', { name: 'A. Lovelace' }) })
                .getAttribute('href'),
        ).toBe('/crm/contacts/7/merges/create?search=lovelace&from=8');
        expect(screen.queryByRole('button', { name: t('contacts.merge.confirm') })).toBeNull();
        expect(screen.queryByRole('link', { current: true })).toBeNull();
    });

    it('shows both sides and the result, and merges at the versions they were read at', async () => {
        show(true);

        expect(
            screen.getByRole('link', { current: true, name: t('contacts.merge.choose', { name: 'A. Lovelace' }) }),
        ).toBeTruthy();
        expect(screen.getByRole('region', { name: t('contacts.merge.result') }).textContent).toContain(
            'a.lovelace@example.org',
        );
        expect(screen.getByRole('link', { name: t('contacts.merge.swap') }).getAttribute('href')).toBe(
            '/crm/contacts/8/merges/create?from=7',
        );
        await userEvent.click(screen.getByRole('button', { name: t('contacts.merge.confirm') }));
        const dialog = screen.getByRole('dialog', {
            name: t('contacts.merge.dialog_title', { from: 'A. Lovelace', into: 'Ada Lovelace' }),
        });
        await userEvent.click(within(dialog).getByRole('button', { name: t('contacts.merge.confirm') }));

        expect(merge).toHaveBeenCalledWith(
            '/crm/contacts/7/merges',
            { version: 3, from: 8, from_version: 5 },
            expect.anything(),
        );
    });

    it('brings the notice into view when someone else changed a contact before the merge', () => {
        show(true, { version: 'Changed meanwhile.' });

        expect(screen.getByText('Changed meanwhile.')).toBeTruthy();
        expect(document.activeElement).toBe(screen.getByRole('alert'));
        expect(scrolled).toHaveBeenCalledWith({ block: 'center' });
    });

    it('leaves the focus where the answer puts it once the merge is confirmed, and hands it back on cancel', async () => {
        show(true);
        const opener = screen.getByRole('button', { name: t('contacts.merge.confirm') });
        merge.mockImplementationOnce((_url, _data, options) => options?.onFinish?.({} as never));

        await userEvent.click(opener);
        await userEvent.click(screen.getByRole('button', { name: t('contacts.cancel') }));
        expect(document.activeElement).toBe(opener);
        await userEvent.click(opener);
        await userEvent.click(
            within(screen.getByRole('dialog')).getByRole('button', { name: t('contacts.merge.confirm') }),
        );

        expect(screen.queryByRole('dialog')).toBeNull();
        expect(document.activeElement).not.toBe(opener);
    });
});
