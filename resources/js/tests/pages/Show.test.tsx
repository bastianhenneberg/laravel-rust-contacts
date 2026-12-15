import { router } from '@inertiajs/react';
import { render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vite-plus/test';

import { type ContactsDuplicate, type ContactsEmailBlock } from '@/wayfinder/pages';

import Show from '../../pages/vendor/contacts/Show';
import { inLocale, shown, words } from '../ui';

const destroy = vi.spyOn(router, 'delete');
const post = vi.spyOn(router, 'post');
const visit = vi.spyOn(router, 'visit');

const duplicate: ContactsDuplicate = {
    id: 8,
    display_name: 'A. Lovelace',
    shares: 'ada@example.com',
    href: '/crm/contacts/8',
    merge: '/crm/contacts/7/merges/create?from=8',
};

describe.each(['de', 'en'])('Show (%s)', (locale) => {
    const t = words(locale);

    beforeEach(() => {
        destroy.mockClear();
        post.mockClear();
        visit.mockClear();
    });

    function show(props: {
        may?: boolean;
        duplicates?: ContactsDuplicate[];
        blocks?: ContactsEmailBlock[];
        errors?: Record<string, string>;
        contact?: typeof shown;
    }) {
        const may = props.may ?? true;
        inLocale(locale, '/crm/contacts/7', props.errors);
        render(
            <Show
                contact={props.contact ?? shown}
                email_blocks={props.blocks ?? []}
                contact_links={[{ label: 'Customer 12', href: '/customers/12' }]}
                possible_duplicates={props.duplicates ?? []}
                edit={may ? '/crm/contacts/7/edit' : null}
                destroy={may ? '/crm/contacts/7' : null}
                merge={may ? '/crm/contacts/7/merges/create' : null}
                export={
                    may
                        ? {
                              vcard: '/crm/contacts/7/export?format=vcard',
                              jscontact: '/crm/contacts/7/export?format=jscontact',
                          }
                        : null
                }
                email_blocks_action={may ? '/crm/contacts/7/email-blocks' : null}
                index="/crm/contacts"
            />,
        );
    }

    it('shows what the contact holds and where it belongs', () => {
        show({});

        expect(screen.getByRole('heading', { level: 1, name: 'Ada Lovelace' })).toBeTruthy();
        expect(
            screen.getByRole('link', { name: t('contacts.show.write', { address: 'ada@example.com' }) }),
        ).toBeTruthy();
        expect(
            screen
                .getByRole('link', { name: t('contacts.show.call', { number: '+49 40 123456' }) })
                .getAttribute('href'),
        ).toBe('tel:+49-40-123456');
        expect(screen.getByText(t('contacts.phone_kinds.mobile'))).toBeTruthy();
        expect(screen.getByText('20095 Hamburg')).toBeTruthy();
        const places = screen.getByRole('region', { name: t('contacts.show.organizations') });
        expect(within(places).getByRole('link', { name: 'Analytical Engines Ltd' }).getAttribute('href')).toBe(
            '/crm/contacts/9',
        );
        expect(within(places).getByText('Engineer')).toBeTruthy();
        expect(screen.getByText('Met at the conference.')).toBeTruthy();
        expect(screen.getByRole('link', { name: 'Customer 12' }).getAttribute('href')).toBe('/customers/12');
        expect(screen.getByRole('link', { name: t('contacts.show.back') }).getAttribute('href')).toBe('/crm/contacts');
    });

    it('marks an address no mail goes to, with why and since when', () => {
        show({ blocks: [{ address: 'ada@example.com', reason: 'complaint', since: '2024-03-01T00:00:00Z' }] });

        const since = new Intl.DateTimeFormat(locale, { dateStyle: 'medium' }).format(new Date('2024-03-01T00:00:00Z'));
        const blocked = t('contacts.show.blocked', { reason: t('contacts.block_reasons.complaint'), since });
        expect(screen.getAllByText(blocked)).toHaveLength(1);
        expect(screen.getByText(blocked).closest('dd')?.textContent).toContain('ada@example.com');
    });

    it('marks no address while none is blocked', () => {
        show({});

        expect(screen.queryByText(new RegExp(t('contacts.show.blocked', { reason: '.*', since: '.*' })))).toBeNull();
    });

    it("shows the birthday in the reader's language, the job title and the web addresses as links", () => {
        show({});

        const details = screen.getByRole('region', { name: t('contacts.show.person') });
        const birthday = new Intl.DateTimeFormat(locale, { dateStyle: 'long', timeZone: 'UTC' }).format(
            new Date(Date.UTC(1985, 11, 10)),
        );
        expect(within(details).getByText(birthday)).toBeTruthy();
        expect(within(details).getByText('Analyst')).toBeTruthy();
        const urls = screen.getByRole('region', { name: t('contacts.show.urls') });
        const website = within(urls).getByRole('link', { name: 'https://ada.example/' });
        expect(website.getAttribute('href')).toBe('https://ada.example/');
        expect(website.getAttribute('target')).toBe('_blank');
        expect(website.getAttribute('rel')).toBe('noopener noreferrer nofollow');
        expect(within(urls).getByText(t('contacts.show.website'))).toBeTruthy();
    });

    it('shows a birthday without its year as a day of a month', () => {
        show({ contact: { ...shown, birthday: '--02-29' } });

        const day = new Intl.DateTimeFormat(locale, { day: 'numeric', month: 'long', timeZone: 'UTC' }).format(
            new Date(Date.UTC(2000, 1, 29)),
        );
        expect(within(screen.getByRole('region', { name: t('contacts.show.person') })).getByText(day)).toBeTruthy();
    });

    it("never makes a link of a web address that isn't http or https", () => {
        const dangerous = ['javascript:alert(1)', 'JavaScript:alert(document.cookie)', 'data:text/html,<b>x</b>'];
        show({ contact: { ...shown, urls: dangerous } });

        const urls = screen.getByRole('region', { name: t('contacts.show.urls') });
        expect(within(urls).queryAllByRole('link')).toHaveLength(0);
        for (const url of dangerous) {
            expect(within(urls).getByText(url)).toBeTruthy();
        }
        expect(document.querySelector('a[href^="javascript" i], a[href^="data" i]')).toBeNull();
    });

    it('blocks mail to an address with the reason chosen', async () => {
        show({});

        await userEvent.click(
            screen.getByRole('button', { name: t('contacts.block.open', { address: 'ada@example.com' }) }),
        );
        const dialog = screen.getByRole('dialog', { name: t('contacts.block.title', { address: 'ada@example.com' }) });
        await userEvent.selectOptions(within(dialog).getByLabelText(t('contacts.block.reason')), 'bounce');
        await userEvent.click(within(dialog).getByRole('button', { name: t('contacts.block.confirm') }));

        expect(post).toHaveBeenCalledWith(
            '/crm/contacts/7/email-blocks',
            { address: 'ada@example.com', reason: 'bounce' },
            expect.anything(),
        );
    });

    it('lifts the block of a blocked address, after asking', async () => {
        show({ blocks: [{ address: 'ada@example.com', reason: 'complaint', since: '2024-03-01T00:00:00Z' }] });

        expect(
            screen.queryByRole('button', { name: t('contacts.block.open', { address: 'ada@example.com' }) }),
        ).toBeNull();
        await userEvent.click(
            screen.getByRole('button', { name: t('contacts.unblock.open', { address: 'ada@example.com' }) }),
        );
        const dialog = screen.getByRole('dialog', {
            name: t('contacts.unblock.title', { address: 'ada@example.com' }),
        });
        expect(destroy).not.toHaveBeenCalled();
        await userEvent.click(within(dialog).getByRole('button', { name: t('contacts.unblock.confirm') }));

        expect(destroy).toHaveBeenCalledWith(
            '/crm/contacts/7/email-blocks',
            expect.objectContaining({ data: { address: 'ada@example.com' } }),
        );
    });

    it('offers only what the account may do', () => {
        show({ may: false });

        expect(
            screen.queryByRole('button', { name: t('contacts.block.open', { address: 'ada@example.com' }) }),
        ).toBeNull();
        expect(screen.queryByRole('link', { name: t('contacts.show.edit') })).toBeNull();
        expect(screen.queryByRole('link', { name: t('contacts.show.merge') })).toBeNull();
        expect(screen.queryByRole('button', { name: t('contacts.show.delete') })).toBeNull();
        expect(screen.queryByRole('button', { name: t('contacts.show.export') })).toBeNull();
    });

    it('tells why an export was refused', () => {
        show({ errors: { id: 'Too many people.' } });

        expect(screen.getByText(t('contacts.export.refused'))).toBeTruthy();
        expect(screen.getByText('Too many people.')).toBeTruthy();
    });

    it('offers the contact as vCard or JSContact', async () => {
        show({});

        await userEvent.click(screen.getByRole('button', { name: t('contacts.show.export') }));

        const dialog = screen.getByRole('dialog', { name: t('contacts.export.title') });
        expect(within(dialog).getByText(t('contacts.export.description'))).toBeTruthy();
        expect(
            within(dialog)
                .getByRole('link', { name: t('contacts.export.vcard') })
                .getAttribute('href'),
        ).toBe('/crm/contacts/7/export?format=vcard');
        expect(
            within(dialog)
                .getByRole('link', { name: t('contacts.export.jscontact') })
                .getAttribute('href'),
        ).toBe('/crm/contacts/7/export?format=jscontact');
        expect(visit).not.toHaveBeenCalled();
    });

    it('deletes the contact at the version it was read at, after asking', async () => {
        show({});

        await userEvent.click(screen.getByRole('button', { name: t('contacts.show.delete') }));
        const dialog = screen.getByRole('dialog', { name: t('contacts.delete.title', { name: 'Ada Lovelace' }) });
        expect(destroy).not.toHaveBeenCalled();
        await userEvent.click(within(dialog).getByRole('button', { name: t('contacts.delete.confirm') }));

        expect(destroy).toHaveBeenCalledWith('/crm/contacts/7', expect.objectContaining({ data: { version: 3 } }));
    });

    it('names possible duplicates with a way to merge them', () => {
        show({ duplicates: [duplicate] });

        expect(screen.getByText(t('contacts.duplicates.title'))).toBeTruthy();
        expect(screen.getByRole('link', { name: 'A. Lovelace' }).getAttribute('href')).toBe('/crm/contacts/8');
        expect(screen.getByText(t('contacts.duplicates.shares', { value: 'ada@example.com' }))).toBeTruthy();
        expect(screen.getByRole('link', { name: t('contacts.duplicates.merge') }).getAttribute('href')).toBe(
            '/crm/contacts/7/merges/create?from=8',
        );
    });

    it('says when someone else changed the contact, and reloads it', async () => {
        show({ errors: { version: 'Changed meanwhile.' } });

        expect(screen.getByText(t('contacts.stale.title'))).toBeTruthy();
        expect(screen.getByText('Changed meanwhile.')).toBeTruthy();
        await userEvent.click(screen.getByRole('button', { name: t('contacts.stale.reload') }));

        expect(visit).toHaveBeenCalledWith('/crm/contacts/7', { preserveState: false });
    });
});
