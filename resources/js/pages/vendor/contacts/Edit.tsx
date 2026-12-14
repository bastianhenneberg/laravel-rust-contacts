import { type PageProps } from '@/wayfinder/pages';

import { ContactForm } from '../../../vendor/contacts/form';
import { PageHeader } from '../../../vendor/contacts/frame';
import { useTranslation } from '../../../vendor/contacts/i18n';

export default function Edit({
    contact,
    display_name,
    version,
    kind_locked,
    choices,
    action,
    back,
}: PageProps<'vendor/contacts/Edit'>) {
    const { t } = useTranslation();

    return (
        <div className="grid gap-8">
            <PageHeader title={t('contacts.form.edit_title', { name: display_name })} />
            <ContactForm
                contact={contact}
                version={version}
                kindLocked={kind_locked}
                choices={choices}
                action={action}
                cancel={back}
            />
        </div>
    );
}
