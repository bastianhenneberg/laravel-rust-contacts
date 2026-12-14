import { Link } from '@inertiajs/react';
import { type ReactNode } from 'react';

import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { type ContactsRow, type PageProps } from '@/wayfinder/pages';

import { PageHeader } from '../../../vendor/contacts/frame';
import { useTranslation } from '../../../vendor/contacts/i18n';
import { type ContactsTableColumn, useDataTable } from '../../../vendor/contacts/ui';

export default function Index({ contacts, pages, query, create }: PageProps<'vendor/contacts/Index'>) {
    const { t } = useTranslation();
    const DataTable = useDataTable();

    const anyLinks = contacts.some((contact) => contact.links.length > 0);
    const columns: ContactsTableColumn<ContactsRow>[] = [
        {
            id: 'name',
            header: t('contacts.columns.name'),
            cell: (contact) => (
                <Link href={contact.href} className="font-medium underline-offset-4 hover:underline">
                    <bdi>{contact.display_name}</bdi>
                </Link>
            ),
        },
        {
            id: 'kind',
            header: t('contacts.columns.kind'),
            cell: (contact) => <Badge variant="outline">{t(`contacts.kinds.${contact.kind}`)}</Badge>,
            showFrom: 'sm',
        },
        {
            id: 'email',
            header: t('contacts.columns.email'),
            cell: (contact) =>
                contact.email && (
                    <a href={`mailto:${contact.email}`} className="underline-offset-4 hover:underline">
                        {contact.email}
                    </a>
                ),
            showFrom: 'md',
            hideable: true,
        },
        {
            id: 'phone',
            header: t('contacts.columns.phone'),
            cell: (contact) =>
                contact.phone && (
                    <a href={contact.phone.uri} className="whitespace-nowrap underline-offset-4 hover:underline">
                        {contact.phone.display}
                    </a>
                ),
            showFrom: 'lg',
            hideable: true,
        },
        {
            id: 'organizations',
            header: t('contacts.columns.organizations'),
            cell: (contact) => contact.organizations.map((name, at) => <bdi key={at}>{name}</bdi>).reduce(between, []),
            showFrom: 'lg',
            hideable: true,
        },
    ];
    // The application may link nothing to a contact; then the column would only ever stand empty.
    const linkColumn: ContactsTableColumn<ContactsRow> = {
        id: 'links',
        header: t('contacts.columns.links'),
        cell: (contact) => (
            <span className="flex flex-wrap gap-1">
                {contact.links.map((link) => (
                    <Badge key={link.href} variant="secondary" asChild>
                        <Link href={link.href}>{link.label}</Link>
                    </Badge>
                ))}
            </span>
        ),
        showFrom: 'md',
        hideable: true,
    };

    return (
        <div className="grid gap-6">
            <PageHeader
                title={t('contacts.title')}
                description={t('contacts.description')}
                actions={
                    create && (
                        <Button asChild>
                            <Link href={create}>{t('contacts.create')}</Link>
                        </Button>
                    )
                }
            />
            <DataTable
                id="contacts"
                label={t('contacts.list.label')}
                columns={anyLinks ? [...columns, linkColumn] : columns}
                rows={contacts}
                rowKey={(contact) => contact.id}
                empty={t('contacts.list.empty')}
                query={{ search: query.search || null, kind: query.kind }}
                pages={pages}
                filters={[
                    { kind: 'search', label: t('contacts.list.search') },
                    {
                        kind: 'select',
                        name: 'kind',
                        label: t('contacts.list.kind'),
                        options: [
                            { value: 'individual', label: t('contacts.kinds.individual') },
                            { value: 'org', label: t('contacts.kinds.org') },
                        ],
                    },
                ]}
            />
        </div>
    );
}

/** The names one after the other, with a comma between two. */
function between(names: ReactNode[], name: ReactNode, at: number) {
    return at === 0 ? [name] : [...names, ', ', name];
}
