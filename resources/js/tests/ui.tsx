import { usePage } from '@inertiajs/react';
import { type ReactNode } from 'react';
import { vi } from 'vite-plus/test';

import { type ContactsChoices, type ContactsFields, type ContactsShown } from '@/wayfinder/pages';

import { type MessageKey, messages } from '../vendor/contacts/i18n';
import { type ContactsTableProps, ContactsUi } from '../vendor/contacts/ui';

// A plain table in place of the application's: the tests check the address book's pages, not how an application
// draws its lists.
function DataTable<T extends object>({
    label,
    columns,
    rows,
    rowKey,
    empty,
    filters,
    query,
    pages,
}: ContactsTableProps<T>) {
    return (
        <>
            {filters?.map((filter) =>
                filter.kind === 'select' ? (
                    <label key={filter.name}>
                        {filter.label}
                        <select name={filter.name}>
                            {filter.options.map((option) => (
                                <option key={option.value} value={option.value}>
                                    {option.label}
                                </option>
                            ))}
                        </select>
                    </label>
                ) : (
                    <label key="search">
                        {filter.label}
                        <input type="search" name="search" />
                    </label>
                ),
            )}
            <table
                aria-label={label}
                data-query={JSON.stringify(query ?? null)}
                data-pages={JSON.stringify(pages ?? null)}
            >
                <thead>
                    <tr>
                        {columns.map((column) => (
                            <th key={column.id}>{column.header}</th>
                        ))}
                    </tr>
                </thead>
                <tbody>
                    {rows.length === 0 ? (
                        <tr>
                            <td>{empty}</td>
                        </tr>
                    ) : (
                        rows.map((row) => (
                            <tr key={rowKey(row)}>
                                {columns.map((column) => (
                                    <td key={column.id}>{column.cell(row)}</td>
                                ))}
                            </tr>
                        ))
                    )}
                </tbody>
            </table>
        </>
    );
}

export function Ui({ children }: { children: ReactNode }) {
    return <ContactsUi DataTable={DataTable}>{children}</ContactsUi>;
}

/** The page is read in `locale` at `url`, with the validation errors `errors`. */
export function inLocale(locale: string, url = '/crm/contacts', errors: Record<string, string> = {}) {
    vi.mocked(usePage).mockReturnValue({ url, props: { locale, errors } } as unknown as ReturnType<typeof usePage>);
}

/** The text of `key` in `locale`, with its placeholders replaced. */
export function words(locale: string) {
    return (key: MessageKey, replace: Record<string, string | number> = {}) =>
        Object.entries(replace).reduce(
            (text, [name, value]) => text.replaceAll(`:${name}`, String(value)),
            messages[locale][key],
        );
}

export const choices: ContactsChoices = { countries: ['DE', 'AT', 'FR'], default_country: 'DE' };

export const ada: ContactsFields = {
    kind: 'individual',
    given_name: 'Ada',
    family_name: 'Lovelace',
    name: null,
    birthday: '1985-12-10',
    job_title: 'Analyst',
    note: 'Met at the conference.',
    emails: [{ address: 'ada@example.com', kind: 'work' }],
    phones: [{ display: '+49 40 123456', uri: 'tel:+49-40-123456', kind: 'mobile' }],
    urls: ['https://ada.example/', 'https://example.org/ada'],
    addresses: [
        {
            kind: 'main',
            label: null,
            street: 'Jungfernstieg 1',
            extended: null,
            postal_code: '20095',
            locality: 'Hamburg',
            region: null,
            country: 'DE',
        },
    ],
};

export const shown: ContactsShown = {
    ...ada,
    id: 7,
    display_name: 'Ada Lovelace',
    version: 3,
    affiliations: [{ id: 9, display_name: 'Analytical Engines Ltd', function: 'Engineer', href: '/crm/contacts/9' }],
    affiliation_count: 1,
};
