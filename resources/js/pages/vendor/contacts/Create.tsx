import { type PageProps } from '@/wayfinder/pages';

import { ContactForm } from '../../../vendor/contacts/form';
import { PageHeader } from '../../../vendor/contacts/frame';
import { useTranslation } from '../../../vendor/contacts/i18n';

export default function Create({ choices, action, index }: PageProps<'vendor/contacts/Create'>) {
    const { t } = useTranslation();

    return (
        <div className="grid gap-8">
            <PageHeader title={t('contacts.form.create_title')} />
            <ContactForm contact={null} choices={choices} action={action} cancel={index} />
        </div>
    );
}
