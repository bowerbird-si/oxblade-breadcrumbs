<ul>@foreach (Breadcrumbs::generate('home') as $crumb)<li>{{ $crumb->title }}</li>@endforeach</ul>
