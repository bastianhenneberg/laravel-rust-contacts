import { render, screen, within } from '@testing-library/react';
import { describe, expect, it } from 'vite-plus/test';

import { type ContactsRow } from '@/wayfinder/pages';

import Index from '../../pages/vendor/contacts/Index';
import { inLocale, Ui, words } from '../ui';

const ada: ContactsRow = {
    id: 7,
    kind: 'individual',
    display_name: 'Ada Lovelace',
    email: 'ada@example.com',
    phone: { display: '+49 40 123456', uri: 'tel:+49-40-123456', kind: 'work' },
    organizations: ['Analytical Engines Ltd', 'Royal Society'],
    links: [{ label: 'Customer 12', href: '/customers/12' }],
    href: '/crm/contacts/7',
};

const pages = { current: 1, last: 1, total: 1, previous: null, next: null };

describe.each(['de', 'en'])('Index (%s)', (locale) => {
    const t = words(locale);

    function show(props: { contacts?: ContactsRow[]; create?: string | null; search?: string }) {
        inLocale(locale);
        render(
            <Ui>
                <Index
                    contacts={props.contacts ?? [ada]}
                    pages={pages}
                    query={{ search: props.search ?? '', kind: null }}
                    create={props.create === undefined ? '/crm/contacts/create' : props.create}
                />
            </Ui>,
        );
    }

    it('lists each contact with a link to it, how to reach it and where it belongs', () => {
        show({});

        expect(screen.getByRole('heading', { level: 1, name: t('contacts.title') })).toBeTruthy();
        const table = screen.getByRole('table', { name: t('contacts.list.label') });
        expect(within(table).getByRole('link', { name: 'Ada Lovelace' }).getAttribute('href')).toBe('/crm/contacts/7');
        expect(within(table).getByText(t('contacts.kinds.individual'))).toBeTruthy();
        expect(within(table).getByRole('link', { name: 'ada@example.com' }).getAttribute('href')).toBe(
            'mailto:ada@example.com',
        );
        expect(within(table).getByRole('link', { name: '+49 40 123456' }).getAttribute('href')).toBe(
            'tel:+49-40-123456',
        );
        expect(within(table).getByText('Royal Society')).toBeTruthy();
        expect(within(table).getByRole('columnheader', { name: t('contacts.columns.links') })).toBeTruthy();
        expect(within(table).getByRole('link', { name: 'Customer 12' }).getAttribute('href')).toBe('/customers/12');
        expect(screen.getByRole('link', { name: t('contacts.create') }).getAttribute('href')).toBe(
            '/crm/contacts/create',
        );
    });

    it('filters by a search and a kind, and leaves an empty search out of the query', () => {
        show({});

        expect(screen.getByLabelText(t('contacts.list.search'))).toBeTruthy();
        const kind = screen.getByLabelText(t('contacts.list.kind'));
        expect(within(kind).getByText(t('contacts.kinds.org'))).toBeTruthy();
        const table = screen.getByRole('table', { name: t('contacts.list.label') });
        expect(JSON.parse(table.dataset.query ?? '')).toEqual({ search: null, kind: null });
    });

    it('says when nothing was found, and offers no new contact to whom may not create one', () => {
        show({ contacts: [], create: null, search: 'nobody' });

        expect(screen.getByText(t('contacts.list.empty'))).toBeTruthy();
        expect(screen.queryByRole('link', { name: t('contacts.create') })).toBeNull();
        const table = screen.getByRole('table', { name: t('contacts.list.label') });
        expect(JSON.parse(table.dataset.query ?? '')).toEqual({ search: 'nobody', kind: null });
    });

    it('shows the column of linked records only when a contact has one', () => {
        show({ contacts: [{ ...ada, links: [] }] });

        const table = screen.getByRole('table', { name: t('contacts.list.label') });
        expect(within(table).getByRole('columnheader', { name: t('contacts.columns.email') })).toBeTruthy();
        expect(within(table).queryByRole('columnheader', { name: t('contacts.columns.links') })).toBeNull();
    });
});
