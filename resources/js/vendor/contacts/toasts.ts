// The wording of the toasts the package flashes after a change. A toast shows on whichever page the change leads to,
// so an application loads these few texts with every page; the rest of the wording comes with the package's pages.
const en = {
    'contacts.toasts.created': 'Contact created.',
    'contacts.toasts.saved': 'Contact saved.',
    'contacts.toasts.deleted': 'Contact deleted.',
    'contacts.toasts.merged': 'Contacts merged.',
    'contacts.toasts.blocked': 'No mail goes to this address any more.',
    'contacts.toasts.unblocked': 'Mail goes to this address again.',
    'contacts.toasts.refused': ':reason',
};

export type ToastKey = keyof typeof en;

const de: Record<ToastKey, string> = {
    'contacts.toasts.created': 'Kontakt angelegt.',
    'contacts.toasts.saved': 'Kontakt gespeichert.',
    'contacts.toasts.deleted': 'Kontakt gelöscht.',
    'contacts.toasts.merged': 'Kontakte zusammengeführt.',
    'contacts.toasts.blocked': 'An diese Adresse geht keine Mail mehr.',
    'contacts.toasts.unblocked': 'An diese Adresse geht wieder Mail.',
    'contacts.toasts.refused': ':reason',
};

export const toasts: Record<string, Record<ToastKey, string>> = { en, de };
