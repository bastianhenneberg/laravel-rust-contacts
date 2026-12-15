import { router } from '@inertiajs/react';
import { render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vite-plus/test';

import Create from '../../pages/vendor/contacts/Create';
import Edit from '../../pages/vendor/contacts/Edit';
import { ada, choices, inLocale, words } from '../ui';

const store = vi.spyOn(router, 'post');
const update = vi.spyOn(router, 'put');
const visit = vi.spyOn(router, 'visit');
const scrolled = vi.fn();
Element.prototype.scrollIntoView = scrolled;

describe.each(['de', 'en'])('Create and Edit (%s)', (locale) => {
    const t = words(locale);

    beforeEach(() => {
        store.mockClear();
        update.mockClear();
    });

    it('creates an organization with an email address, sending no names of a person', async () => {
        inLocale(locale, '/crm/contacts/create');
        render(<Create choices={choices} action="/crm/contacts" index="/crm/contacts" />);

        expect(screen.getByRole('heading', { level: 1, name: t('contacts.form.create_title') })).toBeTruthy();
        await userEvent.type(screen.getByLabelText(t('contacts.form.given_name')), 'Ada');
        await userEvent.selectOptions(screen.getByLabelText(t('contacts.form.kind')), 'org');
        expect(screen.queryByLabelText(t('contacts.form.given_name'))).toBeNull();
        await userEvent.type(screen.getByLabelText(t('contacts.form.name')), 'Analytical Engines Ltd');
        await userEvent.click(screen.getByRole('button', { name: t('contacts.form.add_email') }));
        await userEvent.type(
            screen.getByLabelText(t('contacts.form.email', { position: 1 })),
            'office@engines.example',
        );
        await userEvent.click(screen.getByRole('button', { name: t('contacts.form.store') }));

        expect(store).toHaveBeenCalledWith(
            '/crm/contacts',
            expect.objectContaining({
                kind: 'org',
                given_name: '',
                family_name: '',
                name: 'Analytical Engines Ltd',
                emails: [{ address: 'office@engines.example', kind: 'work' }],
                phones: [],
                addresses: [],
            }),
            expect.anything(),
        );
        expect(store.mock.calls[0][1]).not.toHaveProperty('version');
    });

    it('creates a person with a job title, a birthday without its year and web addresses', async () => {
        inLocale(locale, '/crm/contacts/create');
        render(<Create choices={choices} action="/crm/contacts" index="/crm/contacts" />);

        await userEvent.type(screen.getByLabelText(t('contacts.form.family_name')), 'Lovelace');
        await userEvent.type(screen.getByLabelText(t('contacts.form.job_title')), 'Analyst');
        await userEvent.type(screen.getByLabelText(t('contacts.form.birthday_day')), '9');
        await userEvent.selectOptions(screen.getByLabelText(t('contacts.form.birthday_month')), '4');
        await userEvent.click(screen.getByRole('button', { name: t('contacts.form.add_url') }));
        await userEvent.type(screen.getByLabelText(t('contacts.form.url', { position: 1 })), 'ada.example');
        await userEvent.click(screen.getByRole('button', { name: t('contacts.form.store') }));

        expect(store).toHaveBeenCalledWith(
            '/crm/contacts',
            expect.objectContaining({
                kind: 'individual',
                family_name: 'Lovelace',
                job_title: 'Analyst',
                birthday: '--04-09',
                urls: ['ada.example'],
            }),
            expect.anything(),
        );
        expect(store.mock.calls[0][1]).not.toHaveProperty('birthday_day');
    });

    it('sends a birthday with its year, and none for an organization', async () => {
        inLocale(locale, '/crm/contacts/7/edit');
        render(
            <Edit
                contact={ada}
                display_name="Ada Lovelace"
                version={3}
                kind_locked={false}
                choices={choices}
                action="/crm/contacts/7"
                back="/crm/contacts/7"
            />,
        );

        expect((screen.getByLabelText(t('contacts.form.birthday_year')) as HTMLInputElement).value).toBe('1985');
        await userEvent.click(screen.getByRole('button', { name: t('contacts.form.save') }));
        expect(update).toHaveBeenLastCalledWith(
            '/crm/contacts/7',
            expect.objectContaining({
                birthday: '1985-12-10',
                urls: ['https://ada.example/', 'https://example.org/ada'],
            }),
            expect.anything(),
        );

        await userEvent.selectOptions(screen.getByLabelText(t('contacts.form.kind')), 'org');
        expect(screen.queryByLabelText(t('contacts.form.job_title'))).toBeNull();
        await userEvent.type(screen.getByLabelText(t('contacts.form.name')), 'Analytical Engines Ltd');
        await userEvent.click(screen.getByRole('button', { name: t('contacts.form.save') }));
        expect(update).toHaveBeenLastCalledWith(
            '/crm/contacts/7',
            expect.objectContaining({ kind: 'org', birthday: '', job_title: '' }),
            expect.anything(),
        );
    });

    it('sends a year of two digits as typed, for the server to refuse, instead of filling it up to 0085', async () => {
        inLocale(locale, '/crm/contacts/create');
        render(<Create choices={choices} action="/crm/contacts" index="/crm/contacts" />);

        await userEvent.type(screen.getByLabelText(t('contacts.form.family_name')), 'Lovelace');
        await userEvent.type(screen.getByLabelText(t('contacts.form.birthday_day')), '12');
        await userEvent.selectOptions(screen.getByLabelText(t('contacts.form.birthday_month')), '4');
        await userEvent.type(screen.getByLabelText(t('contacts.form.birthday_year')), '85');
        await userEvent.click(screen.getByRole('button', { name: t('contacts.form.store') }));

        expect(store).toHaveBeenCalledWith(
            '/crm/contacts',
            expect.objectContaining({ birthday: '85-04-12' }),
            expect.anything(),
        );
    });

    it('shows the error of the birthday', async () => {
        inLocale(locale, '/crm/contacts/create');
        render(<Create choices={choices} action="/crm/contacts" index="/crm/contacts" />);
        store.mockImplementationOnce((_url, _data, options) =>
            options?.onError?.({ birthday: 'Not a day.', 'urls.0': 'Not a page.' }),
        );
        await userEvent.click(screen.getByRole('button', { name: t('contacts.form.add_url') }));
        await userEvent.click(screen.getByRole('button', { name: t('contacts.form.store') }));

        expect(await screen.findByText('Not a day.')).toBeTruthy();
        expect(screen.getByText('Not a page.')).toBeTruthy();
    });

    it('adds a postal address in the default country and removes an entry again', async () => {
        inLocale(locale, '/crm/contacts/create');
        render(<Create choices={choices} action="/crm/contacts" index="/crm/contacts" />);

        await userEvent.click(screen.getByRole('button', { name: t('contacts.form.add_address') }));
        const address = screen.getByRole('group', { name: t('contacts.form.address', { position: 1 }) });
        expect((within(address).getByLabelText(t('contacts.form.country')) as HTMLSelectElement).value).toBe('DE');
        await userEvent.click(screen.getByRole('button', { name: t('contacts.form.add_phone') }));
        await userEvent.click(
            screen.getByRole('button', {
                name: t('contacts.form.remove', { item: t('contacts.form.phone', { position: 1 }) }),
            }),
        );

        expect(screen.queryByLabelText(t('contacts.form.phone', { position: 1 }))).toBeNull();
        expect(
            (
                screen.getByRole('combobox', {
                    name: t('contacts.form.type_of', { item: t('contacts.form.address', { position: 1 }) }),
                }) as HTMLSelectElement
            ).value,
        ).toBe('main');
    });

    it('saves a change at the version it was read at, and shows the errors of each field', async () => {
        inLocale(locale, '/crm/contacts/7/edit');
        render(
            <Edit
                contact={ada}
                display_name="Ada Lovelace"
                version={3}
                kind_locked
                choices={choices}
                action="/crm/contacts/7"
                back="/crm/contacts/7"
            />,
        );

        expect(
            screen.getByRole('heading', { level: 1, name: t('contacts.form.edit_title', { name: 'Ada Lovelace' }) }),
        ).toBeTruthy();
        expect((screen.getByLabelText(t('contacts.form.kind')) as HTMLSelectElement).disabled).toBe(true);
        expect(screen.getByText(t('contacts.form.kind_locked'))).toBeTruthy();
        update.mockImplementationOnce((_url, _data, options) =>
            options?.onError?.({ 'emails.0.address': 'Not an email address.', family_name: 'Too long.' }),
        );
        await userEvent.clear(screen.getByLabelText(t('contacts.form.given_name')));
        await userEvent.type(screen.getByLabelText(t('contacts.form.given_name')), 'Augusta Ada');
        await userEvent.click(screen.getByRole('button', { name: t('contacts.form.save') }));

        expect(update).toHaveBeenCalledWith(
            '/crm/contacts/7',
            expect.objectContaining({
                version: 3,
                kind: 'individual',
                given_name: 'Augusta Ada',
                family_name: 'Lovelace',
                name: '',
                phones: [{ number: '+49 40 123456', kind: 'mobile' }],
                note: 'Met at the conference.',
            }),
            expect.anything(),
        );
        expect(await screen.findByText('Not an email address.')).toBeTruthy();
        expect(screen.getByText('Too long.')).toBeTruthy();
        expect(screen.getByRole('link', { name: t('contacts.cancel') }).getAttribute('href')).toBe('/crm/contacts/7');
    });

    it('says when someone else changed the contact meanwhile', async () => {
        inLocale(locale, '/crm/contacts/7/edit');
        render(
            <Edit
                contact={ada}
                display_name="Ada Lovelace"
                version={3}
                kind_locked={false}
                choices={choices}
                action="/crm/contacts/7"
                back="/crm/contacts/7"
            />,
        );
        update.mockImplementationOnce((_url, _data, options) => options?.onError?.({ version: 'Changed meanwhile.' }));

        await userEvent.click(screen.getByRole('button', { name: t('contacts.form.save') }));

        expect(await screen.findByText(t('contacts.stale.title'))).toBeTruthy();
        expect(screen.getByText('Changed meanwhile.')).toBeTruthy();
        expect(document.activeElement).toBe(screen.getByRole('alert'));
        expect(scrolled).toHaveBeenCalledWith({ block: 'center' });
        await userEvent.click(screen.getByRole('button', { name: t('contacts.stale.reload') }));

        expect(visit).toHaveBeenCalledWith('/crm/contacts/7/edit', { preserveState: false });
    });
});
