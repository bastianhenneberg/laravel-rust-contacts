import { createContext, type ReactNode, useContext } from 'react';

/** A column of a list. */
export interface ContactsTableColumn<T> {
    id: string;
    header: string;
    cell: (row: T) => ReactNode;
    hideable?: boolean;
    showFrom?: 'sm' | 'md' | 'lg' | '2xl';
    className?: string;
}

/**
 * A filter above a list, as the application draws its filters: `search` asks the server with every pause in typing,
 * under the query parameter `search`; a `select` under its `name`.
 */
export type ContactsTableFilter =
    | { kind: 'search'; label: string }
    | {
          kind: 'select';
          name: string;
          label: string;
          options: { value: string | number; label: string }[];
          clears?: string[];
      };

/** Where a list stands among its pages, and the links to the pages before and after. */
export interface ContactsTablePages {
    current: number;
    last: number;
    total: number;
    previous: string | null;
    next: string | null;
}

/** A list as the application draws all of its lists; with `query` the server filters it, a page at a time. */
export interface ContactsTableProps<T> {
    id: string;
    label: string;
    columns: ContactsTableColumn<T>[];
    rows: T[];
    rowKey: (row: T) => string | number;
    empty: string;
    query?: Record<string, string | number | null>;
    pages?: ContactsTablePages;
    filters?: ContactsTableFilter[];
    actions?: ReactNode;
}

export type ContactsDataTable = <T extends object>(props: ContactsTableProps<T>) => ReactNode;

const DataTable = createContext<ContactsDataTable | null>(null);

/** Hands the application's table to the address book's pages, so their lists look like all of its lists. */
export function ContactsUi({ DataTable: table, children }: { DataTable: ContactsDataTable; children: ReactNode }) {
    return <DataTable.Provider value={table}>{children}</DataTable.Provider>;
}

export function useDataTable(): ContactsDataTable {
    const table = useContext(DataTable);

    if (!table) {
        throw new Error('laravel-rust-contacts: render its pages inside <ContactsUi DataTable={…}>.');
    }

    return table;
}
